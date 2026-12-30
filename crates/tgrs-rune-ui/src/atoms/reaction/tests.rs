use super::*;
use crate::tokens::install_for_tests;

#[test]
fn a_reaction_has_the_color_of_its_message() {
    install_for_tests();
    let colors = |outgoing, chosen| {
        colors(&Reaction {
            icon: None,
            emoji: "👍",
            count: 3,
            chosen,
            outgoing,
        })
    };
    assert_eq!(
        colors(false, false),
        (P::reaction_in(), P::reaction_in_text())
    );
    assert_eq!(
        colors(true, false),
        (P::reaction_out(), P::reaction_out_text())
    );
    let chosen = P::reaction_chosen_text();
    assert_eq!(colors(false, true), (P::reaction_in_chosen(), chosen));
    assert_eq!(colors(true, true), (P::reaction_out_chosen(), chosen));
}
