const ADMINISTRATOR: &str = "root";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UserKind {
    #[default]
    Own,
    Other,
    Administrator,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PromptUser {
    pub name: String,
    pub kind: UserKind,
}

impl PromptUser {
    pub fn at_home(name: String) -> Self {
        Self::compared_with(&name.clone(), name)
    }

    pub fn compared_with(own_name: &str, name: String) -> Self {
        Self {
            kind: kind_of(&name, own_name),
            name,
        }
    }
}

fn kind_of(name: &str, own_name: &str) -> UserKind {
    if name == ADMINISTRATOR {
        return UserKind::Administrator;
    }
    if name.eq_ignore_ascii_case(own_name) {
        return UserKind::Own;
    }
    UserKind::Other
}
