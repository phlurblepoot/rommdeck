# Measuring frame times

Milestone 2's smoothness target (design 09 §9.6, Acceptance) is **60 fps while scrolling Home and each library layout, with glass on: frame times under 16.7 ms at the 99th percentile**, on the slowest Android device. RommDeck measures this itself; the M2 device checklist points here.

## Turning it on

- **Settings → About → Show frame times**, or a **long press on the version** in the same card. It stays on until RommDeck restarts.
- Builds made for testing can start with it on: `--dart-define=ROMMDECK_FRAME_TIMES=true`.
- Use a **release or profile build** (the CI artifacts are release builds). Debug builds run unoptimised Dart and time frames far slower than users see; their numbers mean nothing.
- Off, nothing is measured and nothing is logged.

## The overlay

A small box in the bottom-left corner, above the button hints:

```
games/carousel · 60 Hz · budget 16.7 ms
now   p50 4.1  p99 12.9 ms  (120)
page  p50 4.3  p99 13.4 ms  0.6% over
      build 3.2  raster 12.7  worst 31.2  60 fps ✓
```

- **First line:** the page (its kind and layout: `home`, `library/grid`, `library/showcase`, `library/xmb`, `games/grid`, `games/carousel`, `games/rows`, `games/list`, `game`, `search`, `downloads`, `settings`, `onboarding/<step>`), the display's refresh rate, and the budget: one refresh interval (16.7 ms at 60 Hz, 8.3 ms at 120 Hz).
- **now:** the latest 120 frames' 50th and 99th percentile frame times, and how many frames that is.
- **page:** the same over every frame since this page opened, and the share of those frames that took longer than the budget.
- **Last line:** the 99th percentile build and raster times (build is Dart: widgets and layout; raster is the GPU thread: glass, blur and images), the worst frame, and whether the page meets the target (✓ green, ✗ red).

A frame's time is the larger of its build and raster times, since the two run in parallel. Flutter only draws while something moves, so an idle page adds nothing. The overlay redraws a few times a second while frames come in, and never by itself.

## The log line

Each page gets a line at info level when you **leave it**, and one for **every 10 seconds of frames** while it stays on screen (a long scroll test gives several lines). Visits with fewer than 30 frames are skipped.

```
frame times: games/carousel (left): 812 frames over 14.2 s; p50 4.1 ms, p90 7.0 ms, p99 12.9 ms, worst 31.2 ms; 0.6% over the 16.7 ms budget (60 Hz); build p99 3.2 ms, raster p99 12.7 ms; 60 fps target met
```

- **(left)** covers the whole visit; **(while on screen)** covers the 10 seconds since the previous line.
- **frames over N s** is the time from the first frame to the last; idle time with no frames counts too.
- **60 fps target met / missed** compares the 99th percentile with 16.7 ms, **whatever the display's refresh rate**. On a 120 Hz panel the budget (and the "% over") is 8.3 ms, so a page can miss the 120 Hz budget yet meet the 60 fps target.
- Percentiles are rounded up to the next 0.1 ms, so they never read better than the frames were.

Where to find the lines:

- **Android:** `adb logcat -s RommDeckCore` (the lines start with `frame times:`).
- **Windows, Linux, macOS:** `logs/rommdeck.log` in RommDeck's app data folder. **Settings → About → Export diagnostics** zips the logs on any device.

Switching the overlay off, or sending RommDeck to the background, writes the current page's line straight away.

## Running the acceptance check

For each of **Home**, the **Library** in each layout (grid, showcase, list) and a **games page** in each layout (grid, carousel, rows, list), on each device:

1. Make sure glass is on: **Settings → Appearance → Performance mode: Off** (Auto may switch to solid panels by itself during the test, which is its job but not what is being measured).
2. Turn on **Show frame times**.
3. Open the page and scroll through it with the controller for at least 10 seconds: hold a direction, jump by letter with L3/R3 on games pages, and go back and forth.
4. Leave the page (B or another tab), then read its `(left)` line. Record the page, p99, worst and "% over".

A page passes when its line says **60 fps target met**. When one misses, the build and raster p99s say where the time went: raster-bound pages point at glass, blur or image decoding; build-bound ones at widgets rebuilding while scrolling.

Then check the other half of the criterion: with **Performance mode: Auto** on a device that cannot keep up, performance mode switches itself on (the log says so, and panels turn solid).
