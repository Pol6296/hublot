//! Le vrai programme, lancé comme le fait la demande d'autorisation : il doit s'arrêter seul, avec son
//! code, sans fenêtre ni fichier. La carte demandée n'existe pas : rien ne peut changer.
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn run(dir: &std::path::Path, args: &[&str]) -> i32 {
    let mut child =
        Command::new(dir.join("hublot.exe")).args(args).current_dir(dir).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code().unwrap();
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            panic!("{args:?} : le programme ne s'est pas arrêté seul");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn le_programme_eleve_ne_fait_que_rendre_un_code() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_hublot"), dir.path().join("hublot.exe")).unwrap();
    let absent = "1;00000000-dead-beef-0000-000000000001;-;-;8.8.8.8";
    for args in [&["--net-apply"][..], &["--net-apply", "calc.exe"], &["--net-apply", absent, "--demo"]] {
        assert_eq!(run(dir.path(), args), 10, "{args:?}");
    }
    // 11 sans les droits d'administrateur, 12 (carte absente) avec, comme sur un serveur d'intégration.
    let code = run(dir.path(), &["--net-apply", absent]);
    assert!([11, 12].contains(&code), "code {code}");
    let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(files, ["hublot.exe"], "ni carnet, ni journal");
}
