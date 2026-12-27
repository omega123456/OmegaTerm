use omegaterm_engine::contract::worktrees::RepositoryPlace;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownWorktree {
    pub name: String,
    pub project: String,
}

impl ShownWorktree {
    pub fn of(place: &RepositoryPlace) -> Option<Self> {
        Some(Self {
            name: place.worktree.clone()?,
            project: place.project.clone(),
        })
    }

    pub fn note(&self) -> String {
        format!("Worktree of {}", self.project)
    }

    pub fn spoken(&self) -> String {
        format!("{}, {}", self.name, self.spoken_origin())
    }

    pub fn spoken_beside(&self, tab_name: &str) -> String {
        if self.name == tab_name {
            return self.spoken_origin();
        }
        self.spoken()
    }

    fn spoken_origin(&self) -> String {
        format!("worktree of {}", self.project)
    }
}
