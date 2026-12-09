use std::time::Duration;

use iced::Task;
use iced::futures::channel::oneshot;

use super::Message;

pub(super) fn after(delay: Duration, message: Message) -> Task<Message> {
    if delay.is_zero() {
        return Task::done(message);
    }
    Task::perform(
        async move {
            let (sender, receiver) = oneshot::channel();
            std::thread::spawn(move || {
                std::thread::sleep(delay);
                let _ = sender.send(());
            });
            let _ = receiver.await;
        },
        move |()| message.clone(),
    )
}
