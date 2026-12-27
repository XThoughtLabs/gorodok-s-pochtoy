//! Печатает файлы звуков и музыки, которые нужны аркадам, по одному в строке.
//! Список берётся из тех же таблиц, что и в игре, поэтому сборка страницы
//! (`arcades-demo/web/sobrat.sh`) не может забыть новый звук.

use arcades_view::resursy::{kody_igr, CHASTI_MUZYKI};
use arcades_view::zvuki::kody_vseh_arkad;

fn main() -> Result<(), String> {
    for kod in kody_vseh_arkad()? {
        println!("zvuki/{kod}.ogg");
    }
    for kod in kody_igr() {
        for chast in CHASTI_MUZYKI {
            println!("muzyka/muz-{kod}-{chast}.ogg");
        }
    }
    Ok(())
}
