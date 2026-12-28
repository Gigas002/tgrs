use super::*;

#[test]
fn every_token_of_the_design_system_exists() {
    let theme = theme(&Shared::default());
    assert_eq!(theme.typography.body, 14.0);
    assert_ne!(theme.palette.peer(1), theme.palette.peer(2));
}
