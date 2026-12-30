//! Which files of a repository its `.gitignore` files exclude. A language server also returns
//! usages in build output, which the search by name never reads.

use std::path::Path;

use ignore::gitignore::Gitignore;

/// Whether a `.gitignore` between `root` and `path` excludes `path` or a folder above it. As in
/// git, the nearest `.gitignore` with a matching rule decides, and a file inside an excluded
/// folder cannot be brought back. False outside `root`.
pub fn is_ignored(root: &Path, path: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(root) else { return false };
    let rules_of = |folder: &Path| Gitignore::new(folder.join(".gitignore")).0;
    let mut rules = vec![rules_of(root)];
    let mut current = root.to_path_buf();
    for part in inside.components() {
        current.push(part);
        let is_dir = current != path;
        let decision =
            rules.iter().rev().map(|rules| rules.matched(&current, is_dir)).find(|decision| !decision.is_none());
        if decision.is_some_and(|decision| decision.is_ignore()) {
            return true;
        }
        if is_dir {
            rules.push(rules_of(&current));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_gitignore_decides() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("app/gen")).unwrap();
        std::fs::write(root.join(".gitignore"), "build/\n*.gen.kt\n").unwrap();
        std::fs::write(root.join("app/.gitignore"), "/gen\n!Keep.gen.kt\n").unwrap();
        let ignored = |path: &str| is_ignored(root, &root.join(path));

        assert!(ignored("app/build/generated/A.kt"));
        assert!(ignored("lib/A.gen.kt"));
        assert!(ignored("app/gen/A.kt"));
        // Its folder is excluded, so the file cannot be brought back.
        assert!(ignored("app/gen/Keep.gen.kt"));
        assert!(!ignored("app/Keep.gen.kt"));
        assert!(!ignored("lib/gen/A.kt"));
        assert!(!ignored("app/src/main/kotlin/A.kt"));
        assert!(!is_ignored(&root.join("app"), &root.join("build/A.kt")));
    }
}
