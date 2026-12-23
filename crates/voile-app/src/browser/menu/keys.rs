use iced::keyboard::{self, Key, key::Named};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Up,
    Down,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pressed {
    Step(Step),
    Run,
    Swallow,
}

pub(super) fn read(event: &keyboard::Event, composing: bool) -> Option<Pressed> {
    let keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    } = event
    else {
        return None;
    };
    let pressed = match key {
        Key::Named(Named::Escape) => return Some(Pressed::Swallow),
        Key::Named(Named::ArrowUp) => Pressed::Step(Step::Up),
        Key::Named(Named::ArrowDown) => Pressed::Step(Step::Down),
        Key::Named(Named::Home) => Pressed::Step(Step::First),
        Key::Named(Named::End) => Pressed::Step(Step::Last),
        Key::Named(Named::Enter | Named::Space) if *repeat => Pressed::Swallow,
        Key::Named(Named::Enter | Named::Space) => Pressed::Run,
        _ => return None,
    };
    if composing {
        None
    } else if modifiers.is_empty() {
        Some(pressed)
    } else {
        Some(Pressed::Swallow)
    }
}

pub(super) fn target<A>(actions: &[Option<A>], from: Option<usize>, step: Step) -> Option<usize> {
    let mut enabled = actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| action.is_some().then_some(index));
    let first = enabled.clone().next();
    let last = enabled.clone().next_back();
    match (step, from) {
        (Step::Down, Some(from)) => enabled.find(|&index| index > from).or(first),
        (Step::Up, Some(from)) => enabled.rfind(|&index| index < from).or(last),
        (Step::Down | Step::First, _) => first,
        (Step::Up | Step::Last, _) => last,
    }
}
