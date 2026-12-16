//! Временная папка для тестов: создаётся пустой и удаляется вместе с содержимым после теста.

use std::fs;
use std::path::{Path, PathBuf};

pub struct TestDir(PathBuf);

impl TestDir {
    /// `name` должно быть уникальным среди тестов: тесты идут параллельно.
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join("shadowcrack-tests").join(format!(
            "{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("создать папку теста");
        TestDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
