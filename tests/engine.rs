use calculator::engine::{Calculator, Const, Func, Key, Memory, Op, Postfix, parse_history, plain, write_history};

/// Presses space-separated keys. A word of digits is typed one digit at a time.
fn run(keys: &str) -> Calculator {
    let mut c = Calculator::default();
    press(&mut c, keys);
    c
}

fn press(c: &mut Calculator, keys: &str) {
    for word in keys.split_whitespace() {
        if word.chars().all(|c| c.is_ascii_digit() || c == '.') {
            for d in word.chars() {
                c.press(if d == '.' { Key::Dot } else { Key::Digit(d as u8 - b'0') });
            }
            continue;
        }
        c.press(match word {
            "+" => Key::Op(Op::Add),
            "-" => Key::Op(Op::Sub),
            "*" => Key::Op(Op::Mul),
            "/" => Key::Op(Op::Div),
            "^" => Key::Op(Op::Pow),
            "root" => Key::Op(Op::Root),
            "=" => Key::Equals,
            "%" => Key::Postfix(Postfix::Percent),
            "!" => Key::Postfix(Postfix::Factorial),
            "sq" => Key::Postfix(Postfix::Square),
            "cube" => Key::Postfix(Postfix::Cube),
            "inv" => Key::Postfix(Postfix::Inverse),
            "neg" => Key::Negate,
            "del" => Key::Backspace,
            "C" => Key::Clear,
            "(" => Key::Open,
            ")" => Key::Close,
            "pi" => Key::Const(Const::Pi),
            "e" => Key::Const(Const::E),
            "e^" => Key::ExpE,
            "10^" => Key::Exp10,
            "2^" => Key::Exp2,
            "EE" => Key::Exponent,
            "rand" => Key::Random,
            "rad" => Key::Angle,
            "mc" => Key::Memory(Memory::Clear),
            "m+" => Key::Memory(Memory::Add),
            "m-" => Key::Memory(Memory::Subtract),
            "mr" => Key::Memory(Memory::Recall),
            "sin" => Key::Func(Func::Sin),
            "cos" => Key::Func(Func::Cos),
            "tan" => Key::Func(Func::Tan),
            "sinh" => Key::Func(Func::Sinh),
            "cosh" => Key::Func(Func::Cosh),
            "tanh" => Key::Func(Func::Tanh),
            "asin" => Key::Func(Func::Asin),
            "acos" => Key::Func(Func::Acos),
            "atan" => Key::Func(Func::Atan),
            "asinh" => Key::Func(Func::Asinh),
            "acosh" => Key::Func(Func::Acosh),
            "atanh" => Key::Func(Func::Atanh),
            "ln" => Key::Func(Func::Ln),
            "log" => Key::Func(Func::Log10),
            "log2" => Key::Func(Func::Log2),
            "sqrt" => Key::Func(Func::Sqrt),
            "cbrt" => Key::Func(Func::Cbrt),
            _ => panic!("unknown key {word}"),
        });
    }
}

#[track_caller]
fn check(keys: &str, want: &str) {
    assert_eq!(plain(&run(keys).display()), want, "keys: {keys}");
}

#[test]
fn arithmetic_and_precedence() {
    check("12 + 7 =", "19");
    check("3 - 10 =", "−7");
    check("2 + 3 * 4 =", "14");
    check("20 - 6 / 2 - 1 =", "16");
    check("( 2 + 3 ) * 4 =", "20");
    check("38670 / 50000 =", "0.7734");
    check("2 * ( 3 + 4 =", "14");
    check("8 / 2 / 2 =", "2");
}

#[test]
fn decimals_and_formatting() {
    check("0.1 + 0.2 =", "0.3");
    check(".5 * 4 =", "2");
    check("1..5 + 1 =", "2.5");
    check("1 / 3 =", "0.333333333333");
    check("1 / 3 = * 3 =", "1");
    check("1234567.8901", "1,234,567.8901");
    check("1234567890123456", "123,456,789,012,345");
    check("999999999999999 - 1 =", "999,999,999,999,998");
    check("999999999999999 + 1 =", "1e15");
}

#[test]
fn percent() {
    check("50 % =", "0.5");
    check("200 + 10 % =", "220");
    check("200 - 10 % =", "180");
    check("200 * 10 % =", "20");
    check("100 + 200 * 10 % =", "120");
}

#[test]
fn editing() {
    check("", "0");
    check("007", "7");
    check("123 del del", "1");
    check("5 del", "0");
    check("5 neg", "−5");
    check("5 neg neg", "5");
    check("5 neg del", "0");
    check("5 * neg 3", "5×(−3)");
    check("5 * neg 3 =", "−15");
    check("5 + * 3 =", "15");
    check("5 + =", "5");
    check("- 5 =", "−5");
    check("12 + 3 C", "0");
    check("12 + 3 del del", "12");
    check("( - 3 + 5 =", "2");
    check(")", "0");
    check("( )", "()");
}

#[test]
fn after_equals() {
    check("2 + 3 = 4", "4");
    check("2 + 3 = * 2 =", "10");
    check("2 + 3 = neg", "−5");
    check("2 + 3 = =", "8");
    check("2 + 3 = = =", "11");
    check("2 + 3 = del", "2+3");
    check("2 + 3 = sq =", "25");
    check("5 / 0 = 7 + 1 =", "8");
    check("5 / 0 = =", "Undefined");
    assert_eq!(plain(&run("12 + 7 =").expression()), "12+7");
    assert_eq!(plain(&run("12 + 7").expression()), "");
}

#[test]
fn undefined_and_overflow() {
    for keys in [
        "5 / 0 =",
        "0 inv =",
        "sqrt 4 neg =",
        "ln 0 =",
        "tan 90 =",
        "asin 2 =",
        "3 neg ! =",
        "0 ^ 1 neg =",
    ] {
        check(keys, "Undefined");
    }
    check("171 ! =", "Overflow");
    check("10 ^ 999 =", "Overflow");
}

#[test]
fn powers_and_roots() {
    check("5 sq =", "25");
    check("2 cube =", "8");
    check("3 neg sq =", "9");
    check("2 ^ 10 =", "1,024");
    check("2 ^ 3 ^ 2 =", "512");
    check("2 ^ 1 neg =", "0.5");
    check("4 inv =", "0.25");
    check("inv 4 =", "0.25");
    check("sqrt 81 =", "9");
    check("cbrt 27 =", "3");
    check("3 root 1000 =", "10");
    check("3 root 8 neg =", "−2");
    check("10^ 3 =", "1,000");
    check("2^ 8 =", "256");
    check("5 10^ 2 =", "500");
    check("e^ 1 =", "2.71828182846");
    check("5 EE 3 =", "5,000");
    check("5 EE 3 neg =", "0.005");
    check("5 EE =", "5");
}

#[test]
fn functions() {
    check("sin 30 =", "0.5");
    check("sin 180 =", "0");
    check("cos 90 =", "0");
    check("cos 60 =", "0.5");
    check("tan 45 =", "1");
    check("asin 1 =", "90");
    check("acos .5 =", "60");
    check("atan 1 =", "45");
    check("rad sin pi =", "0");
    check("rad cos pi / 2 =", "0");
    check("rad asin 1 =", "1.57079632679");
    check("sinh 1 =", "1.17520119364");
    check("cosh 0 =", "1");
    check("tanh 0 =", "0");
    check("asinh sinh 2 =", "2");
    check("acosh 1 =", "0");
    check("atanh .5 =", "0.549306144334");
    check("ln e =", "1");
    check("log 1000 =", "3");
    check("log2 1024 =", "10");
    check("sin 30 neg =", "−0.5");
    check("sin 30 ) neg =", "−0.5");
    check("2 pi =", "6.28318530718");
    check("sin 30 ) + 1 =", "1.5");
}

#[test]
fn factorials() {
    check("0 ! =", "1");
    check("5 ! =", "120");
    check(".5 ! =", "0.886226925453");
    check("170 ! =", "7.25741561531e306");
    // e! is gamma(e + 1).
    check("e ! =", "4.26082047636");
}

#[test]
fn the_example_from_the_design() {
    let c = run("1 / sin pi * e !");
    assert_eq!(plain(&c.display()), "1÷sin(π×e!)");
    check("1 / sin pi * e ! =", "4.31953936249");
}

#[test]
fn memory() {
    check("5 m+ C 3 m+ C mr", "8");
    check("5 m+ C 3 m- C mr =", "2");
    check("5 m+ mc C mr", "0");
    check("2 + 3 = m+ C 2 * mr =", "10");
    assert!(run("5 m+").has_memory());
}

#[test]
fn random_numbers() {
    let values: Vec<String> = (0..5).map(|_| plain(&run("rand =").display())).collect();
    assert!(
        values
            .iter()
            .all(|v| v == "0" || v.starts_with("0.") || v.contains("e−")),
        "{values:?}"
    );
    assert!(values.iter().any(|v| *v != values[0]), "{values:?}");
}

#[test]
fn history_is_kept_and_survives_saving() {
    let mut c = run("2 + 3 = 9 sq = log 100 = 7 = 5 / 0 =");
    let results: Vec<f64> = c.history.iter().map(|e| e.value).collect();
    assert_eq!(results, [5.0, 81.0, 2.0]);
    assert_eq!(parse_history(&write_history(&c.history)), c.history);
    assert!(parse_history("not a number\tn1\n1\tz\n").is_empty());
    c.recall(81.0);
    press(&mut c, "+ 1 =");
    assert_eq!(plain(&c.display()), "82");
}

/// No sequence of keys may crash the app.
#[test]
fn random_key_presses_never_panic() {
    let words =
        "1 2 0 . + - * / ^ root = % ! sq inv neg del ( ) pi e e^ 10^ EE rand rad m+ m- mr mc sin acos ln sqrt cbrt C";
    let words: Vec<&str> = words.split(' ').collect();
    let mut seed = 12345u64;
    let mut c = Calculator::default();
    for _ in 0..200_000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        // Clear and "=" rarely, so that long expressions build up.
        let i = (seed >> 33) as usize % (words.len() * 2);
        let word = words[i % words.len()];
        if i >= words.len() && (word == "C" || word == "=") {
            continue;
        }
        press(&mut c, word);
        assert!(!c.display().is_empty());
        c.expression();
    }
}
