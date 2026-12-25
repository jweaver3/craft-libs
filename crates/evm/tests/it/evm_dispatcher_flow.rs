use craft_evm::{EvmInterface, analyze};

/// Reads the selector: PUSH0 CALLDATALOAD PUSH1 e0 SHR.
const READ: [u8; 5] = [0x5f, 0x35, 0x60, 0xe0, 0x1c];
const REVERT: [u8; 3] = [0x5f, 0x5f, 0xfd];
/// A function that compares its argument with 7 and jumps to the STOP at `stop`.
fn compares(stop: u8) -> Vec<u8> {
    vec![0x5b, 0x60, 4, 0x35, 0x60, 7, 0x14, 0x60, stop, 0x57, 0x5f, 0x5f, 0xfd]
}

/// PUSH1 `to`, JUMPI after `DUP1 PUSH4 selector` and the comparison `op`.
fn check(selector: u32, op: u8, to: u8) -> Vec<u8> {
    let mut code = vec![0x80, 0x63];
    code.extend(selector.to_be_bytes());
    code.extend([op, 0x60, to, 0x57]);
    code
}

fn selectors(found: &EvmInterface) -> Vec<&str> {
    found.functions.iter().map(|f| f.selector.as_str()).collect()
}

/// A number a function compares its argument with is not one more function, and what follows that
/// comparison is not the fallback.
#[test]
fn comparisons_in_a_function_are_not_functions() {
    // The dispatcher in two halves, as solc writes it for more than a few functions.
    let mut code = READ.to_vec();
    code.extend(check(0x2000_0000, 0x11, 28));
    code.extend(check(0x3000_0000, 0x14, 42));
    code.extend(REVERT);
    assert_eq!(code.len(), 28);
    code.push(0x5b);
    code.extend(check(0x1000_0000, 0x14, 42));
    code.extend(REVERT);
    assert_eq!(code.len(), 42);
    code.extend(compares(55));
    code.extend([0x5b, 0x00]);
    let found = analyze(&code).unwrap();
    assert_eq!(selectors(&found), ["0x30000000", "0x10000000"]);
    assert_eq!(found.binary_search_splits, 1);
    assert_eq!(found.fallback, "absent");
}

/// solc's optimizer subtracts for the last function: zero, so equal, goes on to the function.
#[test]
fn a_selector_that_is_subtracted_is_a_function() {
    let mut code = READ.to_vec();
    code.extend(check(0x1000_0000, 0x14, 25));
    code.extend([0x63, 0x20, 0, 0, 0, 0x03, 0x60, 26, 0x57, 0x00]);
    assert_eq!(code.len(), 25);
    code.extend([0x5b, 0x5b]);
    code.extend(REVERT);
    let found = analyze(&code).unwrap();
    assert_eq!(selectors(&found), ["0x10000000", "0x20000000"]);
    assert_eq!(found.functions[1].bytecode_offset, 24);
    assert_eq!(found.fallback, "absent");
}

/// Vyper 0.2 compares the functions that take payments, refuses payments once, then goes on.
#[test]
fn functions_after_a_payment_check_are_found() {
    let mut code = READ.to_vec();
    code.extend([0x80, 0x63, 0x10, 0, 0, 0, 0x14, 0x15, 0x60, 17, 0x57, 0x00]);
    assert_eq!(code.len(), 17);
    // JUMPDEST CALLVALUE ISZERO PUSH1 26 JUMPI PUSH0 PUSH0 REVERT
    code.extend([0x5b, 0x34, 0x15, 0x60, 26, 0x57]);
    code.extend(REVERT);
    code.push(0x5b);
    code.extend([0x80, 0x63, 0x20, 0, 0, 0, 0x14, 0x15, 0x60, 39, 0x57, 0x00, 0x5b]);
    code.extend(REVERT);
    assert_eq!(selectors(&analyze(&code).unwrap()), ["0x10000000", "0x20000000"]);
}
