use std::{fs, io, path::{Component, Path, PathBuf}};

const MANIFEST: &str = ".rush-build";

pub(crate) struct Dirs {
    pub(crate) input: PathBuf,
    output: PathBuf,
    root: PathBuf,
}

impl Dirs {
    pub(crate) fn resolve(root: &Path, input: &Path, output: &Path) -> io::Result<Self> {
        fs::create_dir_all(output)?;
        Ok(Self { input: input.canonicalize()?, output: output.canonicalize()?, root: root.canonicalize()? })
    }

    pub(crate) fn same(&self) -> bool {
        self.input == self.output
    }

    pub(crate) fn nested_output(&self) -> Option<&Path> {
        (!self.same() && self.output.starts_with(&self.input)).then_some(self.output.as_path())
    }

    pub(crate) fn overlap(&self) -> bool {
        self.output.starts_with(&self.input) || self.input.starts_with(&self.output) || self.root.starts_with(&self.output)
    }

    pub(crate) fn clean(&self) -> io::Result<()> {
        if self.overlap() {
            self.remove_listed()
        } else {
            self.remove_all()
        }
    }

    fn remove_all(&self) -> io::Result<()> {
        for entry in fs::read_dir(&self.output)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    fn remove_listed(&self) -> io::Result<()> {
        let manifest = self.output.join(MANIFEST);
        let list = match fs::read_to_string(&manifest) {
            Ok(list) => list,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for rel in list.lines().filter_map(inside_output) {
            let path = self.output.join(rel);
            match fs::remove_file(&path) {
                Ok(()) => self.remove_empty_parents(&path),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        fs::remove_file(manifest)
    }

    fn remove_empty_parents(&self, path: &Path) {
        let parents = path.ancestors().skip(1).take_while(|dir| *dir != self.output);
        for dir in parents {
            if fs::remove_dir(dir).is_err() {
                break;
            }
        }
    }

    pub(crate) fn save_manifest(&self, files: &[String]) -> io::Result<()> {
        let mut list = files.join("\n");
        list.push('\n');
        fs::write(self.output.join(MANIFEST), list)
    }
}

fn inside_output(line: &str) -> Option<PathBuf> {
    let path = Path::new(line);
    let normal = path.components().all(|c| matches!(c, Component::Normal(_)));
    (normal && !line.is_empty()).then(|| path.components().collect())
}