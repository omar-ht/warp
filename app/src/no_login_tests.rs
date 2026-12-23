use super::{SHOW_LOGIN_FILE, skip_login_screen_for};

#[test]
fn the_login_screen_is_skipped_by_default() {
    let home = tempfile::tempdir().expect("temp dir");
    assert!(skip_login_screen_for(Some(home.path())));
    assert!(skip_login_screen_for(None));
}

#[test]
fn the_show_login_file_brings_the_login_screen_back() {
    let home = tempfile::tempdir().expect("temp dir");
    let file = home.path().join(SHOW_LOGIN_FILE);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    std::fs::write(&file, "").expect("write");
    assert!(!skip_login_screen_for(Some(home.path())));
}
