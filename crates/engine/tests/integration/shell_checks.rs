macro_rules! shell_checks {
    ($shells:expr => $($check:ident),+ $(,)?) => {
        $(
            #[test]
            fn $check() {
                $shells.iter().for_each(|shell| super::$check(shell));
            }
        )+
    };
}

pub(crate) use shell_checks;
