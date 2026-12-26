//! Альбом почтальона: марки жителей и подарки городку. День он не меняет.

use super::*;

impl Game {
    pub(super) fn act_in_album(&mut self, id: TargetId, out: &mut Vec<Command>) {
        match id {
            town::ALBUM_GIFTS => {
                out.push(Command::React(Actor::Thing(id)));
                self.sound(content::GIFT, out);
            }
            town::ALBUM_BACK => self.close_album(out),
            _ => {
                if let Some(r) = town::stamp_of(id) {
                    out.push(Command::React(Actor::Thing(id)));
                    out.push(Command::Sound(r.note()));
                }
            }
        }
    }

    pub(super) fn close_album(&mut self, out: &mut Vec<Command>) {
        self.sound(content::ALBUM_CLOSED, out);
        self.open(Scene::Square, out);
    }
}
