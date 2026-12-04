use crate::plan_server::hosted::identity::PersonId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Author {
    Person(PersonId),
    Claude {
        chat: String,
        turn: String,
        asker: Option<PersonId>,
    },
    Suggestion {
        suggester: PersonId,
        accepted_by: PersonId,
        thread: String,
    },
    Repository,
}
