//! Sort requests into folders by tag or by path.

use std::sync::Arc;

use s1post_store::{Doc, FolderDoc, Tree, id_from};

use super::{Builder, Folders, text};
use crate::model::{Operation, Tag};

type Placed<'s, 'a> = Vec<(&'s Operation<'a>, Tree)>;

impl<'a> Builder<'_, 'a> {
    pub(super) fn in_folders(&self, placed: Placed<'_, 'a>) -> Vec<Tree> {
        let has_tags = placed
            .iter()
            .any(|(operation, _)| !operation.tags.is_empty());
        match self.settings.folders {
            Folders::None => placed.into_iter().map(|(_, tree)| tree).collect(),
            Folders::Tags if has_tags => self.by_tags(placed),
            _ => self.by_paths(placed),
        }
    }

    pub(super) fn folder(
        &self,
        key: &str,
        name: &str,
        description: String,
        children: Vec<Tree>,
    ) -> Tree {
        Tree {
            id: id_from(&format!("{} folder {key}", self.id)),
            doc: Arc::new(Doc::Folder(FolderDoc {
                name: text::one_line(name, 200),
                description,
                ..FolderDoc::default()
            })),
            children,
        }
    }

    fn by_tags(&self, placed: Placed<'_, 'a>) -> Vec<Tree> {
        let mut tags: Vec<Tag> = vec![];
        for tag in &self.api.tags {
            if tags.iter().all(|known| known.name != tag.name) {
                tags.push(tag.clone());
            }
        }
        let mut inside: Vec<Vec<Tree>> = tags.iter().map(|_| vec![]).collect();
        let mut loose = vec![];
        for (operation, tree) in placed {
            let Some(name) = operation.tags.first() else {
                loose.push(tree);
                continue;
            };
            let known = tags.iter().position(|tag| tag.name == *name);
            let at = known.unwrap_or_else(|| {
                // Tags used but not declared in the top-level list.
                tags.push(Tag {
                    name,
                    title: name,
                    description: "",
                    docs: None,
                    parent: None,
                });
                inside.push(vec![]);
                tags.len() - 1
            });
            inside[at].push(tree);
        }
        let parent = |at: usize| {
            let name = tags[at].parent?;
            tags.iter().position(|tag| tag.name == name)
        };
        // Tags whose parents form a loop are treated as having none, or the whole loop would vanish.
        let is_loop = |at: usize| {
            let steps = std::iter::successors(parent(at), |at| parent(*at));
            steps.take(tags.len()).any(|one| one == at)
        };
        let parents: Vec<Option<usize>> = (0..tags.len())
            .map(|at| parent(at).filter(|_| !is_loop(at)))
            .collect();
        let mut trees: Vec<Tree> = self.nested(None, &tags, &parents, &mut inside);
        trees.append(&mut loose);
        trees
    }

    fn nested(
        &self,
        parent: Option<usize>,
        tags: &[Tag],
        parents: &[Option<usize>],
        inside: &mut [Vec<Tree>],
    ) -> Vec<Tree> {
        let mut trees = vec![];
        for (at, tag) in tags.iter().enumerate() {
            if parents[at] != parent {
                continue;
            }
            let mut children = self.nested(Some(at), tags, parents, inside);
            children.append(&mut inside[at]);
            if children.is_empty() {
                continue;
            }
            let docs = text::link(tag.docs);
            let description = text::paragraphs(&[tag.description, &docs]);
            let key = format!("tag {}", tag.name);
            trees.push(self.folder(&key, tag.title, description, children));
        }
        trees
    }

    fn by_paths(&self, placed: Placed<'_, 'a>) -> Vec<Tree> {
        let mut root = Branch::default();
        for (operation, tree) in placed {
            root.place(operation.path, tree);
        }
        // A prefix every address has, such as `/api/v1`, does not help grouping.
        while root.items.is_empty() && root.branches.len() == 1 {
            root = root.branches.remove(0);
        }
        self.trees(root)
    }

    fn trees(&self, branch: Branch) -> Vec<Tree> {
        let mut folders = vec![];
        let mut items = vec![];
        for mut one in branch.branches {
            while one.items.is_empty() && one.branches.len() == 1 {
                let inner = one.branches.remove(0);
                one = Branch {
                    name: format!("{}/{}", one.name, inner.name),
                    ..inner
                };
            }
            // A folder with a single request costs an extra click and saves no space.
            if one.count() < 2 {
                items.append(&mut one.items);
                continue;
            }
            let (name, key) = (one.name.clone(), format!("path {}", one.path));
            let children = self.trees(one);
            folders.push(self.folder(&key, &name, String::new(), children));
        }
        folders.append(&mut items);
        folders.extend(branch.items);
        folders
    }
}

#[derive(Default)]
struct Branch {
    name: String,
    path: String,
    branches: Vec<Branch>,
    items: Vec<Tree>,
}

impl Branch {
    fn place(&mut self, path: &str, tree: Tree) {
        let path = path.split(['?', '#']).next().unwrap_or_default();
        let mut here = self;
        for part in path.split('/') {
            if part.is_empty() || part.contains('{') {
                continue;
            }
            let at = here.branches.iter().position(|one| one.name == part);
            let at = at.unwrap_or_else(|| {
                here.branches.push(Self {
                    name: part.to_owned(),
                    path: format!("{}/{part}", here.path),
                    ..Self::default()
                });
                here.branches.len() - 1
            });
            here = &mut here.branches[at];
        }
        here.items.push(tree);
    }

    fn count(&self) -> usize {
        self.items.len() + self.branches.iter().map(Self::count).sum::<usize>()
    }
}
