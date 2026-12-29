use std::{fs, path::Path};

/// Интерфейс кладём в программу без проверок и снимков (ui/test весит в сто раз больше самого интерфейса).
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("dist");
    for e in fs::read_dir(from).expect("ui").flatten() {
        let (p, name) = (e.path(), e.file_name());
        if name == "test" || name == "mock.js" {
            continue;
        }
        if p.is_dir() {
            copy(&p, &to.join(name));
        } else if p.extension().is_some_and(|x| x == "html") {
            // строка с заглушкой нужна только в браузере, в программе такого файла нет
            let page = fs::read_to_string(&p).expect("read ui");
            let page: String = page.lines().filter(|l| !l.contains("js/mock.js")).map(|l| format!("{l}\n")).collect();
            fs::write(to.join(name), page).expect("copy ui");
        } else {
            fs::copy(&p, to.join(name)).expect("copy ui");
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=../ui");
    let dist = Path::new("dist");
    let _ = fs::remove_dir_all(dist);
    copy(Path::new("../ui"), dist);
    tauri_build::build()
}
