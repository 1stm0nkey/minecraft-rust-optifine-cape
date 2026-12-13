use mod_api::prelude::*;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread;

struct DecodedCape {
    username_lower: String,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
}

enum CapeEntry {
    Loading,
    Ready(TextureId),
    Missing,
}

#[derive(Default)]
pub struct OptiFineCapes {
    cache: Arc<Mutex<HashMap<String, CapeEntry>>>,
    pending_upload: Arc<Mutex<VecDeque<DecodedCape>>>,
}

#[mod_api::horizon_mod]
impl Hooks for OptiFineCapes {
    fn on_client_tick(&mut self, host: &mut ClientHost) {
        // 1. Загружаем декодированные текстуры в рендер из главного потока
        let mut queue = self.pending_upload.lock().unwrap();
        while let Some(cape) = queue.pop_front() {
            // Сверьте точное имя метода создания текстуры в локальном rustdoc horizon-mod-api
            if let Some(tex_id) = upload_cape_texture(host, cape.rgba, cape.width, cape.height) {
                self.cache
                    .lock()
                    .unwrap()
                    .insert(cape.username_lower, CapeEntry::Ready(tex_id));
            } else {
                self.cache
                    .lock()
                    .unwrap()
                    .insert(cape.username_lower, CapeEntry::Missing);
            }
        }
        drop(queue);

        // 2. Проверяем игроков рядом и назначаем плащ
        for player in host.world().players() {
            let username = player.name().to_string();
            let key = username.to_lowercase();

            let state = {
                let map = self.cache.lock().unwrap();
                match map.get(&key) {
                    Some(CapeEntry::Ready(id)) => Some(*id),
                    Some(CapeEntry::Loading) | Some(CapeEntry::Missing) => continue,
                    None => None,
                }
            };

            if let Some(tex_id) = state {
                // Сверьте точное имя метода назначения плаща в локальном rustdoc horizon-mod-api
                apply_player_cape(host, player.id(), tex_id);
                continue;
            }

            // 3. Запускаем скачивание в фоне, чтобы не вешать клиент
            self.cache.lock().unwrap().insert(key.clone(), CapeEntry::Loading);
            let pending_clone = Arc::clone(&self.pending_upload);
            let cache_clone = Arc::clone(&self.cache);

            thread::spawn(move || {
                match download_optifine_cape(&username) {
                    Some((rgba, width, height)) => {
                        pending_clone.lock().unwrap().push_back(DecodedCape {
                            username_lower: key,
                            rgba,
                            width,
                            height,
                        });
                    }
                    None => {
                        cache_clone.lock().unwrap().insert(key, CapeEntry::Missing);
                    }
                }
            });
        }
    }
}

fn download_optifine_cape(username: &str) -> Option<(Vec<u8>, u32, u32)> {
    let url = format!("http://s.optifine.net/capes/{}.png", username);
    let resp = ureq::get(&url).call().ok()?;
    if resp.status() != 200 {
        return None;
    }

    let mut bytes = Vec::new();
    resp.into_reader().read_to_end(&mut bytes).ok()?;

    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(pad_to_pow2(img.into_raw(), w, h))
}

fn pad_to_pow2(raw: Vec<u8>, w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let (mut tw, mut th) = (64u32, 32u32);
    while tw < w || th < h {
        tw *= 2;
        th *= 2;
    }
    if tw == w && th == h {
        return (raw, w, h);
    }

    let mut out = vec![0u8; (tw * th * 4) as usize];
    for y in 0..h {
        let src = (y * w * 4) as usize;
        let dst = (y * tw * 4) as usize;
        let len = (w * 4) as usize;
        out[dst..dst + len].copy_from_slice(&raw[src..src + len]);
    }
    (out, tw, th)
}

fn upload_cape_texture(
    _host: &mut ClientHost,
    _rgba: Vec<u8>,
    _width: u32,
    _height: u32,
) -> Option<TextureId> {
    // Подставьте вызов регистрации RGBA-текстуры из ClientHost по документации вашего SDK
    None
}

fn apply_player_cape(_host: &mut ClientHost, _player_id: EntityId, _tex_id: TextureId) {
    // Подставьте вызов назначения плаща сущности игрока из ClientHost по документации вашего SDK
}