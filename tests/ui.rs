use std::path::PathBuf;

use calculator::CalculatorApp;
use eframe::egui::Vec2;
use egui_kittest::{Harness, kittest::Queryable};

const PHONE: Vec2 = Vec2::new(387.0, 860.0);
const SMALL: Vec2 = Vec2::new(320.0, 560.0);

fn app(size: Vec2, dir: Option<PathBuf>) -> Harness<'static> {
    let mut app = CalculatorApp::new(dir);
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| app.show(ui))
}

fn tap(h: &mut Harness, keys: &str) {
    for k in keys.split(',') {
        h.get_by_label(k).click();
        h.run();
    }
}

fn save(h: &mut Harness, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build");
    std::fs::create_dir_all(&dir).unwrap();
    h.render().unwrap().save(dir.join(name)).unwrap();
}

#[test]
fn basic() {
    let mut h = app(PHONE, None);
    tap(&mut h, "3,8,6,7,0,÷,5,0,0,0,0,=");
    save(&mut h, "basic.png");
}

#[test]
fn scientific() {
    let mut h = app(PHONE, None);
    tap(&mut h, "Mode,Scientific,1,÷,sin,π,×,e,x!");
    save(&mut h, "scientific.png");
}

#[test]
fn small_phone_with_long_numbers() {
    let mut h = app(SMALL, None);
    tap(
        &mut h,
        "Mode,Scientific,9,8,7,6,5,4,3,2,1,0,1,2,3,×,9,8,7,6,5,4,3,2,1,0,1,2,×,1,2,3,4,5,6,7,8,9",
    );
    save(&mut h, "small.png");
}

#[test]
fn menu() {
    let mut h = app(PHONE, None);
    tap(&mut h, "Mode");
    save(&mut h, "menu.png");
}

/// egui panics on a character its fonts lack, so show every key and symbol once.
#[test]
fn every_key_can_be_drawn() {
    let mut h = app(PHONE, None);
    tap(
        &mut h,
        "Mode,Scientific,5,m+,m−,mr,mc,m+,Clear,Clear,(,1,x squared,x cubed,),x to the y,2,+,e to the x,3",
    );
    tap(
        &mut h,
        "+,10 to the x,4,+,1 over x,2,+,square root,5,),−,cube root,6,),×,3,y root,8,+,ln,7,),+,log 10,9,)",
    );
    tap(
        &mut h,
        "=,0,.,8,x!,+,cos,tan,1,EE,2,±,),),+,Rand,Backspace,sinh,cosh,tanh,0,),),),%,Angle unit,=",
    );
    tap(
        &mut h,
        "Clear,2nd,2 to the x,3,+,log 2,8,),+,inverse sin,inverse cos,inverse tan,1,),),)",
    );
    tap(&mut h, "+,inverse sinh,inverse cosh,inverse tanh,0");
    save(&mut h, "second.png");
    tap(&mut h, "2nd,Clear,8,÷,0,=");
    save(&mut h, "undefined.png");
}

#[test]
fn history_and_settings_are_remembered() {
    let dir = std::env::temp_dir().join(format!("calculator-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = app(PHONE, Some(dir.clone()));
    tap(
        &mut h,
        "2,+,3,=,Mode,Scientific,Angle unit,9,x squared,=,square root,8,1,=,2,x to the y,1,0,=",
    );

    // As if the app had been closed and opened again.
    let mut h = app(PHONE, Some(dir.clone()));
    h.get_by_label("sin");
    tap(&mut h, "History");
    save(&mut h, "history.png");
    tap(&mut h, "92 = 81");
    tap(&mut h, "+,1,=,History");
    h.get_by_label("81+1 = 82");
    tap(&mut h, "Clear history,Done");
    let saved = std::fs::read_to_string(dir.join("history")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(saved, "");
}
