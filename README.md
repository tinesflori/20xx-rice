# 20XX rice

[English](README.en.md) · **Русский**

Тёмно-красная «пиксельная» тема для Arch/EndeavourOS на Openbox + LXDE:
динамическая палитра под обои, пиксельные иконки, polybar, rofi, dunst,
zsh с автодополнением, TUI-плеер SoundCloud.

![скриншот](docs/screenshot.png)

## Что внутри

- **Динамическая тема** — `ember-theme` вытаскивает палитру из обоев и перекрашивает
  GTK, Openbox, polybar, kitty, rofi, dunst, иконки и подписи рабочего стола.
- **Сторож обоев** — `ember-watch` ловит смену обоев в pcmanfm и перекрашивает всё сам.
- **Галерея обоев** — `Super+W`, превью в rofi, выбор в один клик.
- **Пиксельные иконки** — папки/диски/корзина перерисовываются в 8-бит стиле и
  перекрашиваются под палитру.
- **polybar** — рабочие столы, кликабельный список окон, эквалайзер cava,
  CPU/RAM, батарея, звук, сеть, счётчик обновлений, часы.
- **Анимации окон** — плавное появление/закрытие и переключение столов,
  мягкие пружины (нужен форк picom, флаг `--with-animations`).
- **Эффект кассеты** — VHS-оверлей: сканлайны, зерно, бегущая полоса,
  со звуками вставки и извлечения. `Super+Shift+V`.
- **zsh** — автодополнение из истории, подсветка синтаксиса, промпт с git и кодом
  возврата, `eza`/`bat`/`zoxide`/`fzf` вместо голых `ls`/`cat`.
- **Меню питания** — `Super+Esc`: блокировка, выход, перезагрузка, выключение.
- **Экран блокировки** — `Super+L`, i3lock-color в палитре текущих обоев.
- **Запись экрана** — `Super+Shift+R` (вкл/выкл), файлы в `~/Видео`.
- **dunst** — уведомления в стиле темы.
- **tmux** — статус-бар в палитре.
- **MUSIC** — TUI-плеер SoundCloud на Rust (ratatui + mpv), поиск на русском
  и английском, очередь, плейлисты, лайки. Обложка трека показывается справа
  (kitty graphics, с кэшем в `~/.cache/ember/covers`).

## Требования

- Arch Linux или EndeavourOS
- Openbox + LXDE (скрипты рассчитаны на `lxde-rc.xml`, lxpanel не нужен)
- Для темы GTK нужен `Arc-Dark` (`arc-gtk-theme-eos` в EndeavourOS,
  `arc-gtk-theme` в AUR)
- Для иконок — `Qogir-Dark` (`eos-qogir-icons` в EndeavourOS)
- Для плеера — `rust` (`cargo`). Без него установщик поставит Python-версию
  (`ember-music.py`), она работает так же, но медленнее.

## Шрифты

Нужны **два** шрифта, оба open source (SIL OFL 1.1) и скачиваются установщиком:

| Шрифт | Лицензия | Где используется |
|---|---|---|
| DotGothic16 | OFL-1.1 | интерфейс, терминал, панель, заголовки окон |
| JetBrains Mono | OFL-1.1 | запасной шрифт в терминале |

Вручную (если нет интернета):

```bash
mkdir -p ~/.local/share/fonts/pixel
# положить туда DotGothic16-Regular.ttf и JetBrainsMono-*.ttf
fc-cache -f ~/.local/share/fonts
```

Проприетарных файлов в репозитории нет — подробности в [THIRD_PARTY.md](THIRD_PARTY.md).

## Установка

```bash
git clone https://github.com/tinesflori/20xx-rice ~/20xx-rice
cd ~/20xx-rice
./install.sh
```

Опции:

| Флаг | Что делает |
|---|---|
| `--with-zapret` | включает HTTP-мост через zapret SOCKS (127.0.0.1:987) |
| `--set-shell` | делает zsh основной оболочкой |
| `--with-animations` | собирает picom с анимациями окон (ветка pijulius) |
| `--skip-packages` | не трогать pacman (если всё уже стоит) |

### Готовый бинарник плеера

Если не хочется собирать Rust, возьми статический бинарник из
[Releases](https://github.com/tinesflori/20xx-rice/releases/latest) — он собран
под musl, не тянет glibc и работает на любом x86_64-дистрибутиве:

```bash
mkdir -p ~/.local/bin
curl -L -o ~/.local/bin/ember-music \
  https://github.com/tinesflori/20xx-rice/releases/latest/download/ember-music-linux-x86_64
chmod +x ~/.local/bin/ember-music
```

Для звука всё равно нужен `mpv` в системе: `sudo pacman -S mpv` (или пакет
`mpv` из репозитория дистрибутива). Обложки рисуются через kitty graphics.

После установки перезайди в сессию LXDE.

## Горячие клавиши

| Клавиши | Действие |
|---|---|
| `Super+Return` | терминал |
| `Super+E` | лаунчер rofi |
| `Super+W` | галерея обоев |
| `Print` / `Super+Shift+S` | скриншот области |
| `Super+Shift+W` | перекрасить под текущие обои |
| `Super+Shift+V` | эффект кассеты (вкл/выкл) |
| `Super+Shift+R` | запись экрана (вкл/выкл) |
| `Super+L` | заблокировать экран |
| `Super+Esc` | меню питания |
| `Super+Space` | меню Openbox |
| `Super+Q` / `Super+F` | закрыть / развернуть |

## Плеер SoundCloud

```bash
ember-music          # интерфейс
ember-music кино     # сразу поиск
```

Управление: `/` поиск, `Enter` играть, `Tab` переключить **результаты/очередь**,
`a` добавить в очередь, `A` добавить все результаты, `d` удалить из очереди,
`u` лайки пользователя SoundCloud, `s` сохранить плейлист, `l` загрузить
плейлист, `space` пауза, `n`/`p` треки, `←`/`→` перемотка (или клик по полосе),
`+`/`-` звук, `r` переподключить, `q` выход.

Очередь сохраняется между запусками (`~/.config/ember/queue.json`),
плейлисты — в `~/.config/ember/playlists.json`.

Плеер ходит в API SoundCloud напрямую и сам достаёт `client_id`. Если сеть
блокирует медиа — включи zapret и запусти с `--with-zapret`, либо VPN.

## Структура

```
config/    готовые конфиги (подставляется @HOME@)
scripts/   ember-theme, ember-taskbar и остальные скрипты
src/music/ плеер MUSIC на Rust (cargo build --release)
assets/    генератор обоев, иконка плеера, xbm для Openbox
systemd/   пользовательские службы
```

## Обои

В репозитории **нет** чужих артов. Установщик генерирует обои процедурно,
а свои картинки кладите в `~/.wallpapers/` и выбирайте через `Super+W` —
палитра подстроится автоматически.

## Откат

Установщик кладёт бэкап в `~/.config-backup-<дата>`.
`./uninstall.sh` вернёт последний бэкап и уберёт установленные файлы.

## Лицензия

MIT — см. `LICENSE`. Сторонние шрифты (DotGothic16, JetBrains Mono) — OFL,
скачиваются отдельно.
