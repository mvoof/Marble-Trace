# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **GPUI preview:** Try the native Windows app with Standings, multi-monitor layouts, automatic layout switching, and keyboard or controller shortcuts for editing and interacting with the overlay.

## [0.33.0] — 2026-12-18

### Added

- **Relative:** Show each driver's tire compound in a movable column. It's off by default.
- **Weather, Relative and Standings:** See how much rubber was on the track at the start of the session. Weather lets you toggle track usage and wetness separately.
- **Telemetry files:** See the database size and free space by clearing stored lap analysis and setups or deleting imported .ibt files before a selected date, while keeping session statistics.
- **Fuel:** Show an optional per-lap target below average consumption to stretch a stint by one lap. The average changes color to show whether you're on target.
- **Widget chips:** Choose colored, neutral, or frameless chips for Sector Matrix lap times, the Fuel pit forecast, Lap Log's best lap, and Coach's reference lap.

### Changed

- **Website:** Find Relative Map under Awareness and see updated Fuel and Pit Line screenshots, including the separate limiter plate.
- **Fuel:** Larger lap estimates now line up in a separate row below each consumption figure. The header and summary repeat fewer units.
- **Pit Line:** The redesigned speed gauge lets you hide the yellow acceleration preview and show LIM ON/OFF on a separate plate so the gauge stays visible with the limiter on.
- **Relative and Standings:** The footer now uses a thermometer for air temperature, a road for track temperature, waves for wetness and a wrench for pit stops.
- **Website:** Preview widgets in the cockpit, browse the gallery, compare laps and try overlay controls on the redesigned homepage.
- **Frameless chips:** Bold, muted labels and a wider gap make the values easier to distinguish.

### Fixed

- **Pit Line:** The Over the limit preview now shows the red overspeed warning instead of the active limiter.
- **Overlays:** If the WebView2 renderer crashes, the affected overlay tries to reload automatically. Each overlay gets one attempt every 60 seconds. Another crash during that time won’t trigger a retry.
- **Session deletion:** If Windows blocks deletion of a telemetry file, the dialog reports the error and the session stays in the history.
- **Input Trace:** Corner speed boxes keep a fixed width as the numbers change, with a small gap between them above or below the speed and gear.
- **App Updates:** Fixed installer links that pointed to the release draft and broke after publication.
- **Fuel:** Widget previews now show the configured fuel averaging window.
- **Widget settings:** Option buttons fill the row and wrap long labels so the text stays readable in narrow panels.

## [0.32.0] — 2026-12-11

### Added

- **Screen Pages:** Added pages for monitors and browser screens, hotkeys to switch screens or pages, and optional swipe navigation on phones and tablets. In the editor, choose or add pages on the left and configure page hotkeys on the right. Per-screen paging hotkeys work across layouts. Show Page and Hold Page target a specific page in a specific layout.

### Fixed

- **App Updates:** Fixed installer downloads failing when GitHub’s anonymous API rate limit is reached.
- **Track Map:** Fixed the layout editor applying the sample map’s saved angle to the current track. The editor now keeps the current track’s rotation.
- **Browser Screens:** Fixed the add-screen dialog closing when the name was already taken. It now shows an error or offers to reuse a matching screen from another layout.
- **Browser Screens:** Fixed Keep Awake turning off when video playback ended.
- **Browser Screens:** Fixed controls sometimes staying visible past three seconds after a tap.

## [0.31.0] — 2026-12-07

### Changed

- **LED Flags:** Stretch the single matrix in either direction to add more blocks and more LEDs per block. The default size is still 232×232 px.
- **Layout Editor:** Choose which screen to set or clear the background for directly in the “…” menu, including in the All monitors view.
- **Settings:** Session table filters remember the period, session types and whether to show bots. These choices, header appearance and automatic opening of the current recording are saved in the settings file.
- **Incident Tracker:** Removed the red border near the disqualification limit.
- **Popups:** Removed the shadows around popovers, menus, tooltips and dialogs in the main window and overlay editor.

### Added

- **Browser Screens:** Use one link for OBS and other browsers. Click a hidden QR code to reveal it and the access token. The settings card groups the link, background and sizing controls next to the QR code. Rotate a screen from settings or the layout editor. The chosen orientation is kept when a device first connects. Tap the screen to show fullscreen and Keep Awake controls. On HTTP, Keep Awake uses an experimental mode whose effectiveness depends on the device and browser. The button shows whether the mode has started.
- **Browser Screen Sharing:** “Serve layouts to other devices” now enables access from the local network in one step. If you previously limited sharing to this PC, sharing starts off after the update. Turn it back on to share screens on your local network.
- **Home — Statistics:** Switch between With bots and Without bots in the Now card or in Settings → Telemetry Files. Your choice is saved across restarts.
- **Main Window — Header Animation:** Choose Auto, Wave or Holiday Branches in Settings → General → Appearance. Auto shows holiday branches from December 1 through January 15 and the wave the rest of the year. When branches are visible, choose their placement, decorations, lights and cursor sparkles. One switch turns off the header animation and its effects.
- **Website — Winter Decorations:** From December 1 through January 15, the header has spruce branches, ornaments and twinkling lights. Use the snowflake by the footer copyright to choose the decorations, lighting, snowfall and cursor sparkles. The website remembers your choices.
- **Analysis — Current Session:** Load the current session’s recording and setup manually or automatically after returning to the garage. You can still add, hide and remove individual laps.
- **Relative — Lap Status Colors:** Choose when driver names show lap-ahead and lap-behind colors. Race only is the default, with All sessions and Off also available.

### Fixed

- **Layout Editor:** The “+ Widget” menu in the left panel opens upward when there is too little space below, keeping the widget list visible.
- **LED Flags and Flat Flags:** Show flags that are already active when the widget starts. The pace car now appears on LED Flags even with Always Show turned off.
- **Live Positions:** Widget settings now explain that positions follow progress on track after the race starts and best lap times in practice and qualifying.

## [0.30.0] — 2026-11-29

### Added

- **Relative — Session Header and Footer:** See session type, driver count, SOF, laps and time above the table, with temperatures, track wetness, pit stops, incidents and penalties below. Relative and Standings now share controls for individual items and separate chip styles for each bar. Turn off all items in a bar to hide it.
- **Standings** gains a choice of colored, neutral or frameless chips in the header and footer of each widget instance. Final laps, urgent countdowns and incident warnings keep their signal colors.
- **Standings and Relative — Chip Labels:** Choose text or icons separately for the header and footer. For example, the surface chip can show a road icon beside the track condition.
- **Relative — Speed Column:** Turn on Speed to see how fast nearby cars are going in km/h or mph. It starts after Gap and can be dragged to another position. Hide the unit labels for a narrower column.
- **Application Updates — Download Progress:** See how much of the update has downloaded in the banner and in Settings → Updates. A progress bar shows the downloaded and total size when the server provides it. If the total is unknown, a spinner appears alongside the amount received.
- **Standings — ±iR Forecast:** Choose **Driver** to see each driver's projected change, or **You** to see how your iRating would change if you finished at that position in your class.
- **Safe Rejoin:** A compact HOLD/CLEAR widget for getting back on track after a spin or an off-track. Set the gap you need and optionally see how long to wait, how many cars to let pass, or how much time you have to start rejoining.
- **Weather — Weather Conditions:** Hide the current condition, such as Overcast, together with its icon. Air temperature and forecast have their own switches.

### Changed

- **F9 Overlay Editing:** Switch the live layout from any monitor, open the widget picker for that monitor, and control grid visibility and snapping independently. Finish editing exits F9 mode on every monitor.
- **Website — Widget Gallery:** Refresh the widget examples and screenshots, including the pit exit, towing and input trace layouts.
- **Website — Homepage:** Refine the brand marks and footer attribution; the cockpit widgets keep their positions while scaling with the screen, up to the source image size.

### Fixed

- **Standings and Relative — Position Color:** Corrected a setting description that said it also changed the color of your car number.
- **Standings:** Fixed positions, gaps and iRating estimates falling out of sync during overtakes, classified cars disappearing when live telemetry dropped, and stale lap deltas appearing on untimed laps.
- **Standings — Official Positions:** Fixed duplicate positions at race starts when one driver's published race position matched another driver's starting grid slot.
- **Track Map — Incident Outlines:** Fixed an issue where incident outlines could disappear, especially when following the player, or appear shorter than the same incidents shown with a fill.

## [0.29.0] — 2026-11-19

### Added

- **Voice Crew — German, French and Brazilian Portuguese:** Add voice packs and Piper voices for all three languages. Piper 1.5 is downloaded on demand with a portable Python runtime; the app keeps its worker and voice model loaded while the crew is speaking.
- **Translations:** Add German, French, and Brazilian Portuguese to the main window, widget settings, and website.
- **Home — Your Statistics:** Marble Trace reads the sim's telemetry files (`.ibt`) into a statistics database of its own, while the sim is closed. Home greets you by name, with what is on now in one strip under the title; your last race with its track outline, finish, incidents and best lap; this week's time in the car, distance, clean laps and podium rate, each against the week before; a year of the days you drove; the cars and tracks you drove longest; and your sessions, filtered by period, track or car, session type and bots, 20 to a page. When iRacing does not save telemetry files, Home offers to switch that on.
- **Analysis — Compare Laps:** Open a session, pick its laps and compare them on stacked charts — delta to the reference lap, speed, throttle, brake, gear, steering, RPM, and any other channel through "+ Channel" — with one cursor across every chart and the track map, which draws the laps with their sectors and where the car's nose pointed. Zoom by wheel or drag, on the map and the charts alike. The Setup tab shows the garage setup the lap was driven with. Each timed lap's telemetry and setup are kept in the statistics database, so the analysis works after the `.ibt` is gone, and the lap set stays across restarts. A session can be deleted from the database, its files too if you wish.
- **Settings — Telemetry Files:** Choose the folder the statistics read from, read every file again, see the files that could not be read and why, and export your sessions as CSV.
- **Widgets — Preview at Real Size:** A widget's preview fits the widget in the room it has, or shows it at its own size with Fit / 1:1, scrolling and dragging by hand when it is larger. The preview's scenario is picked in the title row, as in the layout editor.
- **Layouts — Import and Export:** A layout can be exported to a file and imported on another PC.
- **Layout Editor — Monitor Map and Identify:** The editor draws your monitors as they stand on the desk, with their model and resolution, and Identify shows each monitor's number on the screen itself. Three views: all monitors, one monitor full size in the window, or editing on the monitor itself. "+ Widget" puts a widget in the middle of the chosen monitor, and the widget list shows only what is placed.
- **Standings and Relative — Column Order:** Drag the columns in the settings to change their order in the table. Every column, the position and driver too, can now be switched off.
- **Header Animation:** A calm wave behind the main window's header, coloured once the sim is connected. Settings → General → Appearance switches it off.
- **Twitch Chat Commands:** Viewers type `!pos`, `!gap`, `!lap`, `!best`, `!sof`, `!car`, `!info`, `!weather`, `!lastrace`, `!fuel` or `!commands` in your Twitch chat and Marble Trace replies there from your account with live session data. Off by default, with a switch per command and two limits against spam: a cooldown per command and a minimum time between any replies; `!fuel` and `!lastrace` start switched off. Needs one more Twitch sign-in to grant the permission to post in chat.
- **Team Names in Standings:** In team events the team sits under the driver's name, in a smaller size. The name steps down a size so rows grow as little as possible, and a setting switches it off.
- **Session Survives a Restart:** Restarting Marble Trace or the sim mid-session keeps the fuel history and average, the lap log, your best lap's sectors, the pit stop count and pit auto mode switched off. A new session starts clean as before. The lap you restart on is not measured.
- **Standings — Interval and Delta Columns:** The interval is the gap to the car right above; the delta is the last lap against the one before it, green when faster and red when slower.
- **Standings and Relative — Pit Time on the Badge:** A car on pit road shows how long it has been there, on its PIT badge; the pit-in badge reads IN, a car leaving reads OUT and one in the garage GAR. A towed player reads TOW, with the tow counting down.
- **Standings — Personal Best:** When the lap just run is the driver's best of the session, the last lap turns green and the best-lap chip takes a green frame. The class best stays purple.
- **Pit Service — Tyre Pressures:** In interact mode each tyre has a − and + beside its tread, and two new hotkeys raise or lower all four at once. Presses add up on the tyre — amber while you dial — and go to the sim as one order once you stop, turning green. The step is set beside the fuel step under Pit Strategy: 1, 2, 3 or 5 kPa, or 0.25, 0.5 or 1 psi. The sim takes a pressure only with the change, so a tyre you adjust is also ordered.
- **Pit Service — Repair Done:** Once the repair your stop needed has run out, the repair row says REPAIR DONE · GO in green.
- **Lap Log — Settings:** Pace loss bars draw the delta as a bar of the time lost; the delta column can be hidden, narrowing the widget; a row height of narrow, medium or wide; and the BEST chip and the average can each show always, once there is a time, or never.
- **Sector Matrix — Settings:** PRED, LAST and BEST can each show always, once there is a time, or never; with LAST and BEST both hidden the footer goes. The lap progress bar can be switched off. A predicted lap you had switched off stays off.
- **Relative — Distance:** A setting adds the distance to each car, in white after the gap, in meters or feet by the unit system setting. It is measured bumper to bumper along the track, like the radar, so a car alongside reads the same in both.
- **Input Trace — Your Own Wheel:** A new wheel style takes a picture of your own wheel: PNG, JPG, WebP, SVG, GIF or BMP, up to 20 MB. It is shrunk to 384 px and kept next to the settings file, is fitted inside the wheel's place without moving the rest of the widget, and turns with the steering. The settings panel shows it under the button, which spins until the picture is in. Remote screens load the custom picture too.
- **Settings — Last Good Copy:** Every start that reads the settings file cleanly keeps a copy of it, `settings.last-good.json`. If the file is later found unreadable — after a crash or a power loss mid-save — the warning banner offers to restore that copy and shows when it was made; the unreadable file is kept beside it.
- **Voice Crew — Cheat Sheet:** A new button on the Crew page saves the voice commands of your pack, with your edits, as a page in the pack's language and opens it in the browser: fuel, tyres, repairs and other pit orders, questions about the race and your own questions, each with what it does, the phrases that call it and a reply the engineer may give, and the words for each value. Ctrl+P prints it or saves a PDF. Save the changes before exporting.
- **Input Trace — Corner Speeds Layout:** The corner speeds can sit below the speed and gear, above them, or beside them in a column. Without the speed and gear, they can stand in a column of their own, and the widget narrows to it.

### Changed

- **Layout Editor — Widget Hotkeys:** The enabled keyboard button is green. Widget hotkeys can be added and removed in the widget settings as well as in Settings → Hotkeys.
- **Main Window — Redesign:** A refreshed navigation brings Home, Widgets, Layouts, Crew and Analysis together, with settings and layout editing reorganized into a wider, clearer interface. Remote screens are now called browser screens.
- **Auto-switch by Car Class and Car:** Each layout card says when it is shown: a session, a car class or a car, picked from every car iRacing has, and every session kind counts. A situation belongs to one layout, and the most specific one wins: a car over a class, a class over a session. A class rule follows your own car's class, so a GT3 car counts as GT3 in an "All Cars" class too. The Auto-switch block says what you are in now and the layout it puts on screen, or that no layout fits. Your session layouts carry over as rules.
- **Widgets — Redesign:** Widgets have a refreshed visual style and clearer layouts, with saved sizes adjusted where needed to fit the new designs.
- **Relative — Finished and Retired Cars:** The Relative reads a car's state as Standings does. A car that took the checkered flag shows the checkered flag and is no longer greyed out once it parks in the garage, a retired car is greyed out, and after the session ends nobody is greyed out for being in the garage.
- **Voice Crew — Car Numbers:** A car number is said and heard as a number — "thirty three", "zero seven", "five hundred twelve" — instead of digit by digit, and any car in the session can be asked about, up to 999. The crew listens for the numbers of the cars in the session only, so a number no car wears is not heard. Who is ahead or behind is answered without the driver's name. In Chinese, 200–299 are said with 两.
- **Track Map — Start/Finish Line:** The start/finish is a checkered bar across the track, as on the Analysis map, in place of the flag on a callout line. It keeps its size on screen when the map follows your car.
- **Voice Crew — Tyre Words:** Russian hears софт, медиум, хард and слик, "мягкую", "среднюю", "жёсткую" and "меняем на …"; English hears "softs".

### Removed

- **Second-Copy Warning:** The app no longer warns at startup about a leftover `.msi` installation next to the `-setup.exe` one. If you still have such a copy, remove it through Windows **Apps & features**.

### Fixed

- **Voice Crew — French and Chinese:** French Piper voices no longer exit on IPA characters the old executable could not handle. Chinese fuel commands no longer include `加仑`, which the recognition model does not know.
- **Settings File — Safe Saves:** A save cut short by a crash or a power loss could leave the settings file empty or half-written; the old file now stays whole until the new one is complete. A settings file saved from Notepad no longer locks the settings, a file another program holds for a moment at start is read again instead of being taken as broken, and Reset settings can no longer be undone by a save still on its way.
- **Track Map — Rotations Kept:** An unreadable track settings file no longer has the angles of every other track replaced by the one you turn next.
- **Locked Settings File:** With the settings file unreadable, closing Marble Trace wrote an empty file over it, losing what was left of it, and Reset settings came back to the same warning after the restart. The file is now left as it is, and a reset starts on defaults.
- **Twitch Chat:** The chat could fail to connect right after startup, so no messages arrived and chat commands went unanswered. It now connects.
- **Settings Saved Right Away:** The voice crew settings, the car length and the interact mode settings were written to disk only when the main window closed, so a crash or a forced close lost them. Every setting is now saved within half a second of the change.
- **Update Checks:** Only the main window checks for updates now, on your schedule once the settings have loaded. Every overlay window used to check as well, on the default schedule.
- **Engine Panel — Oil Pressure:** Oil pressure always read 0.0 bar; it now shows the real pressure, in bar or psi.
- **Fuel — One Strategy for the Car:** The low fuel warning, the averaging window and counting laps under yellow were set in each Fuel widget, but only one widget's values were used — a change in any other was shown and ignored. They are now set once, in a Fuel Strategy card under Shared Values beside the pit strategy, and every Fuel widget on every screen follows them. Your values are carried over from the widget the app was using.
- **Pit Service — Projected Position:** The `P5 → P8` estimate now counts the time the pit lane itself costs, measured from the stops the field makes, on top of the standing still, and shows on the way to the pits, not only in the box. A car a lap down right behind you no longer counts as a place lost, a car more than half a lap back still does, and the estimate no longer needs the Relative widget on screen to work.
- **TCR Badge:** A TCR class with the Audi RS3 LMS Gen2 in it is badged TCR, not by the series name the sim gives it.
- **Incident Count:** The Incident Tracker takes the count as the sim gives it. Started mid-session, it no longer counts from zero while the standings footer reads the right number, and a momentary drop of the session number no longer starts a new session.
- **Invisible Dash — Depth and Curvature Sliders:** The two sliders in the widget's settings had shrunk to nothing and could not be moved; they now span the panel.
- **Incident Warning:** The warning comes five incidents short of the session's own limit or the next penalty, and stays quiet when the session has no limit; before, it fired at a fixed 15 or two short of the limit.
- **Overlay Window Order:** After the game or a screenshot tool puts an overlay behind it, the overlay returns on top automatically without taking focus from the game.

## [0.28.0] — 2026-11-03

### Added

- **Voice Crew:** A race engineer you talk to. Hold push-to-talk and ask for fuel, tyres, a compound, a fast repair or a clean windscreen, or ask about the gaps, who is ahead or behind, your position, laps left, lap times, the pit order or the weather. The engineer answers out loud and sets the pit order. Speech is recognised and spoken on your own PC, in English, Russian, Spanish or Chinese; the speech model and the voices are downloaded on the new Crew page, where every sentence it listens for and every reply it gives can be edited, and a command pack can be exported and imported.
- **Crew Radio Widget:** The engineer's side of the radio on the overlay: what you said, the reply while it is spoken, and a ✓ or ✗ beside a pit command once the sim took it or refused it.
- **Radio Widget:** Who is talking on the radio: the car number in its class colour, the driver's name and the channel they are on — your own voice too, while you hold push-to-talk.
- **Radio Mic in Standings and Relative:** A mic beside the name of the driver on the air, in the colour of their channel.
- **ABS Widget:** The ABS setting from the cockpit, 0 to 12, beside a badge that lights yellow while ABS is working. The level can be switched off to keep only the badge, and the widget hides itself on cars without an ABS adjustment.
- **Corner Speeds:** Input Trace, Race Dash and Invisible Dash can show the entry, apex and exit speeds of the corner ahead, taken from your reference lap, with your speed coloured against them. Input Trace also gets its own speed and gear block, on either side of the graph, and colours the steering line while the car slides.
- **Shift Blink:** The gear in Input Trace, Race Dash and Invisible Dash can take the rev zone colour and flash at the shift point.
- **Coach — Time per Corner Phase:** The call row shows the corner in three figures — braking, apex and throttle — against your reference lap, and the trace shades each phase.
- **Pit Line — Speed Limit Plate:** The pit speed limit sits on a plate above the bars.
- **Lap Counter Setting:** Timer and Standings count the session's lap, the leader's, by default; a setting switches either to your own.
- **G-Meter — Rings and Axes:** The scale rings and the axes can each be switched off.

### Changed

- **Flat Flags:** A new look — each flag a row with an icon and a slanted colour band — and nothing blinks any more.
- **Sector Matrix:** Larger times, easier labels, and the running sector coloured by its delta.
- **G-Meter:** A hairline grid and a solid rim that lengthens with the load replace the glow band.
- **Timer:** The clocks sit in two columns, lap and position share one plate, and the lap shown is the session's unless you choose your own.
- **Lap Log:** No arrow before the live lap number.

### Fixed

- **Voice Crew Fuel Units:** Explicitly spoken liters and gallons are now converted correctly in every language; a number without a unit still follows the selected unit system.
- **Coach Without a Reference After a Reload:** An overlay window opened or reloaded mid-session now picks up the reference lap at once; before, the coach compared against nothing until your next best lap.
- **Coach Trace Drawn as Steps:** The reference and live traces are now drawn as smooth lines, not a staircase — most visibly on long tracks like the Nordschleife.
- **Pace Car Parked on Track:** At tracks where the pace car parks in a pocket off the racing line, such as Zolder, it is no longer shown as out on circuit, and it no longer raises a stopped-car incident.
- **Safety Rating Estimate on the Nordschleife:** The Incident Tracker now scores the Nordschleife on the 73 corners its race results count, not 154, so the estimate matches the result.
- **Standings Header Setting:** The switch labelled "Session Progress" hid the whole header; it is now called Session Header, and a separate switch hides only the lap counter.
- **Engine Panel Values Overflowing:** Switching cells on or off no longer leaves values drawn too large and spilling into their neighbours.
- **Car Number Badge Width:** In Standings and Relative the car number badge is always three digits wide, so one- and two-digit numbers line up.
- **Rare Crashes:** A few rare cases in the lap log and in reading game controllers no longer crash the app.

## [0.27.0] — 2026-10-20

### Added

- **Overlay Update Rate:** Settings → Overlay sets how often the overlay redraws: 60, 30, 20 or 15 Hz.

### Changed

- **Smoother Game With the Overlay On:** The overlay now updates on one steady clock, 30 Hz by default, and widgets no longer animate between updates. In our tests the game's 1% low FPS rose from 69 to about 97 and stutters dropped to a third.
- **Radar During the Formation Lap:** While the field is lined up behind the pace car, the radar shows the cars in your own column ahead and behind, and no warnings or threat colours. The other column is not drawn: iRacing does not say which side it is on.
- **New Logo:** Marble Trace has a new mark, in the app, on its icon and on the website.

### Fixed

- **Crash on Remote Screen Reload:** Refreshing a remote screen, such as an OBS browser source, could crash the app.
- **"Class 0" Instead of GT4:** A GT4 field with the BMW M4 G82 GT4 Evo or the Ford Mustang GT4 is now badged GT4 in AI and hosted sessions, not "Class 0".
- **Battery Bar Jumping at 99%:** The battery widget no longer changes width when the charge drops from 100 to 99.

## [0.26.0] — 2026-10-12

### Added

- **Incident Tracker Widget:** Your session incidents against the limit, penalties served and how far the next one is, an estimate of your Safety Rating at the flag, and how many clean corners it takes to break even. The SR estimate is based on [Nishizumi-SR](https://github.com/nishizumi-maho/Nishizumi-SR).
- **Track-Cut Slowdown in Flags:** The slow-down flag iRacing shows for cutting the track now appears in the LED and flat flag widgets and on driver rows.
- **Resulting Fuel in Pit Service:** The fuel order now shows the level the tank will have after the stop.

### Changed

- **Each Screen Has Its Own Widgets:** In the layout editor every monitor and remote screen lists all widgets with its own switch, so putting a widget on a second screen is one click. Copies of a widget live within one screen, a widget can no longer be dragged off its screen, and the inspector can move a widget to another screen, copy settings from another copy or reset them. Your layouts are converted automatically.
- **Hotkeys and Pit Orders Without the Settings Window:** Keyboard shortcuts, controller buttons and automatic pit orders now run in the app's core, so they work with every window minimized.
- **Proximity Radar Scope:** The radar now has a single radius in meters (the widget's size only zooms it), distances on the axis, gaps written at the rim, optional car numbers, and a beam that grows denser towards the edge.
- **Live iRating Estimate:** Standings now estimate iRating with the original irating formula, per class, counting cars without a position as non-starters.
- **Delta HUD Is Now Delta:** The widget is renamed; your settings stay as they were.
- **About Section:** Settings gain an About section with the trademark notice.

### Fixed

- **Player Ranked First While in the Pits:** Standings no longer put you in the lead when the sim sends a bogus position while you sit in the pit stall; cars without a position are sorted to the bottom.
- **Pace Car Stuck on "Pit Out":** The pace car parked on the pit lane is no longer shown as leaving the pits.
- **Widget Copies Lost Their Rounded Plate:** A copy of a widget now keeps the same frame shape as the original.

## [0.25.0] — 2026-10-01

### Added

- **Wheel-to-Wheel Widget:** A duel view of the car right next to you — number, class position and the speed of each car side by side.
- **Battery and DRS Widgets:** For hybrid and formula cars: battery charge, deploy and regen at a glance, and a DRS indicator that hides itself on cars without DRS.
- **Horizontal Weather Layout:** The weather widget can now be laid out horizontally, with a forecast strip.
- **Track Map Follow View as a Circle:** The follow view can be cropped to a circle, with an optional background.
- **Incident Penalties in Standings:** Standings can show how many incident points have earned a penalty and how far the next one is.
- **Twitch Follows and Subs:** Stream chat now shows new follows and subscriptions.
- **Qualifying Visibility for Relative:** Relative can be hidden during qualifying, like other widgets.
- **Laps Under a Local Yellow in Fuel:** A setting to count or skip laps driven under a local yellow when averaging fuel use.

### Changed

- **One Installer Instead of Two:** Marble Trace is now shipped only as the `-setup.exe` installer. The `.msi` was never used by the auto-updater and made it possible to end up with two separate installations of the app. **If you installed Marble Trace from the `.msi`, remove it through Windows "Apps & features" and install once from `-setup.exe`** — your settings, layouts and bindings are kept, they do not live in the installation folder.
- **Class Badges:** Car class badges are now taken from a list of known cars, so classes are named correctly even in AI and hosted sessions.
- **Standings Near the Bottom:** When you are on the last visible row, Standings now also shows the cars right behind you.

### Fixed

- **False Incidents:** Hard braking and running wide on exit are no longer marked as incidents.
- **Fuel Tank Larger Than Allowed:** Fuel calculations now respect the series fuel limit instead of the full tank size.
- **Last Digit Jumping to a New Line:** Numbers in widgets no longer wrap their last digit onto a second line.
- **Incident Zones in Solo Qualifying:** Incident zones are no longer shown on the maps when you qualify alone.
- **Running an Old Copy Looked Like Broken Settings:** When a second, outdated copy of Marble Trace is started — usually from a shortcut left behind by an earlier install into another folder — the app now says so, naming both folders and versions, instead of only reporting that the settings were written by a newer version.

## [0.24.0] — 2026-09-15

### Changed

- **One Remote Screen, Every Layout:** A remote screen is now the device itself rather than a screen belonging to one layout. The same phone or tablet keeps its link and its place across all your layouts, and adding it to another layout reuses the screen you already set up instead of creating a second one.
- **Lighter Telemetry per Window:** Each window is now sent only the data its own widgets ask for. A monitor showing a clock no longer receives the fast per-car data a track map on another monitor needs, so the overlay does less work for the same picture.

### Fixed

- **Pace Car Stayed on Screen in the Pits:** Fixed the pace car still being shown while it sat in the pit lane, even with the "hide in pits" option on.
- **The Checkered Flag in Standings:** Fixed when a driver is marked as finished. The badge now appears on the driver's own crossing of the line — the leading group used to stay unmarked until the session wound down, because the flag was read from the moment the sim showed it to your car rather than from the moment each driver took it. A driver who crosses the line and then leaves the session keeps the checkered flag instead of being marked as towed, and a car towed right after the line keeps its finish too.
- **Fuel Bar Did Not Match the Order:** Fixed the fuel bar in Pit Service being drawn against the tank instead of the fuel level you actually ordered.
- **Remote Screens Stayed Blank in the Released App:** Fixed a device opening a remote screen and getting an empty page in the downloaded build, where the same screen worked when the app was run from source.
- **Remote Screens Ignored Auto-Hide:** Fixed widgets set to hide themselves staying visible on remote and stream screens.
- **No Country Flags in the Layout Editor:** Fixed the sample drivers in the layout editor preview showing no country flags, so the flag column looked empty while placing a widget.

## [0.23.0] — 2026-09-11

### Added

- **Close Battle Widget:** A widget for the fight you are actually in rather than the whole table: cars near you stand on a vertical distance axis — ahead above, behind below, you in the middle — each plate sitting where the car really is, with class badge, number, name, distance and gap. A glow builds from the side someone is closing from, the columns can be switched off one by one, and the axis and your own line can be recoloured or hidden.
- **Pit Line Widget:** The pit speed plate and the approach rail leave the Pit Service widget and become a widget of their own, in a vertical or a horizontal layout. Pit Service keeps the order alone and is now only as wide as its digits.
- **Widget Copies and Stream Screens:** A layout can hold several copies of the same widget — one on the screen you race on, another on a stream screen with its own columns, scale and settings. Screens meant for OBS have a mode of their own: no background of their own, no status card, and a link that can be narrowed to a single widget so you can place them in your scene one at a time. The layout editor also gains an inspector listing every widget on the layout.
- **Companion Apps:** A new settings section finds the other programs on your rig — wheelbase software, voice apps, telemetry tools — and starts them with Marble Trace, then closes the ones you marked when you quit. Programs that need administrator rights are launched through Windows' own consent dialog instead of failing quietly.
- **Proximity Radar — Round Scope:** The radar is redrawn as a circular scope with its own range, range rings, axes, a tracking beam and background textures, plus sliders for car and beam opacity. The radar bar now switches on with the spotter, and the scope works to a range you set yourself.
- **G-Meter — Round Dial:** The dial becomes the friction circle itself. The LAT/LON footer is gone; the ring numbers sit on the dial, the loaded quadrant is washed in colour and carries the pair of values, and the ring turns red when the load runs past it.
- **Standings and Relative — Columns and Badges:** The car number moves next to the position as a class-coloured badge, rows get the class marker the class headers carry, and an optional country flag column sits before the driver. Gap, last lap, best lap, the pit indicator and the car number can each be switched off, the driver-name column is now a width you set rather than whatever space is left, the informational columns can be dimmed, and the safety rating badge has three styles to choose from.
- **Standings — Cleaner Header and Footer:** Track, session, car count and SOF sit on the left of the header as plain text and the clock and lap count on the right; the clock turns yellow in the last five minutes and red in the last one, and a lap race announces its FINAL lap. Incidents move down to the footer next to the pit counter, and drivers without a lap can be hidden in practice and qualifying.
- **Track Map and Relative Map — Flagged Sectors:** Sectors under a local yellow are drawn on both maps and fade out once the incident is cleared.
- **Input Trace — Wheel and Pedals:** The steering block can take a wheel silhouette of your choice, with a centre-grip stripe in a colour you set so a round rim still shows its rotation, and the pedal bars can show their percentages.
- **Delta — Its Own Plate:** The delta number sits on a plate of its own, and switching the reference lap is announced on the widget so you know what you are being measured against.
- **Weather — Optional Compass Ring:** The compass ring can be hidden while keeping the wind arrow and the car.
- **Pit Service — Compact Panel:** The approach rail folds into the panel as a two-leg bar, the speed row reads the margin to the limit and carries the limiter state itself, the tyre corners show the in-tread check and the ordered pressure, and the small orders share one chip row.
- **Layout Editor — Visible Resize Handles:** A selected widget shows at rest which sides and corners can actually be pulled, instead of making you hover to find out, and widgets render against sample telemetry while you place them so you can see the room they will really need.
- **Distance Between Bumpers:** Proximity is now measured bumper to bumper rather than centre to centre, with the car length as an app-level setting.

### Changed

- **Lighter Overlay:** The flag board's LED blink now runs off one shared timer instead of one animation per diode, which cost the overlay 10–20 fps on its own; widgets that read fast telemetry no longer redraw through React, and hidden widgets do not render at all.

### Fixed

- **The Coach Never Got a Reference Lap:** Fixed a genuine personal best failing to become the coach's reference lap when the sim published the time late or published it unchanged, which left the coach silent for the rest of the session while the lap log recorded the same lap fine.
- **Checkered Flag Shown a Lap Early:** Fixed a timed race marking every car finished the moment the clock expired, while the leader was still on the white-flag lap — a driver a lap down got a checkered badge on the lap they were shown the white flag.
- **Lap Races Showed 168:00:00:** Fixed the timer and the standings header printing a week-long countdown in a lap-limited race. A lap race now counts up, and the clock in qualifying and practice keeps counting down as it should.
- **Pace Car and Spectators Counted in the Field:** Fixed the car count including the pace car and spectators, and fixed the pace car row in Relative growing to two lines when the flag column was on.
- **The Layout Switched Under You:** Fixed the session auto-switch swapping the layout while the layout editor was open, and fixed the opposite problem — the overlay staying on the wrong layout for as long as an editor window nobody was looking at stayed open. The editor and the overlay now follow two separate layouts, and clicking a layout opens that one.
- **Widget Edits Landing in the Wrong Layout:** Fixed an edit made on the overlay being echoed back after a layout switch and applied to the layout you had moved to.
- **Wind Arrow Pointed the Wrong Way in OBS:** Fixed the wind arrow keeping its drawn direction on stream screens and remote devices, where every ordinary browser drew it correctly.
- **Widgets Page Listed Copies:** Fixed the widget catalog in Settings showing a widget twice when the layout held a copy of it, and showing the English description instead of the translated one.
- **Class Badges Read "GT3-Class":** Fixed class labels written with a hyphen or a slash keeping their filler word in the three-character badge column.

## [0.22.1] — 2026-08-22

### Fixed

- **Signing In to Twitch Failed in the Released Build:** Fixed Twitch rejecting the sign-in with `invalid client` in the downloaded app, while the same sign-in worked when the app was built from source. The released build carried the wrong Twitch application identifier, so the chat widget could not be authorized at all.

## [0.22.0] — 2026-08-22

### Added

- **Widgets on Your Phone or Tablet:** A layout can now have screens with no monitor behind them. Marble Trace serves those screens over your local network, so a phone, a tablet or a second PC on the same Wi-Fi opens one in its browser and shows live widgets — the same widgets, the same settings, the same telemetry as on the overlay, with nothing to install on the device. A remote screen is built like any other: it is added and dragged around the layout editor next to your monitors, its widgets travel with it, and a **Tidy remote screens** button lays them out in rows under the desktop.

  The new **Remote screens** section in Settings switches the server on, shows the address it is serving on and how many devices are connected, and sets the port and how often telemetry is pushed (5–60 Hz). Every screen gets a QR code to point the device's camera at instead of typing `192.168.x.x:8787` by hand, a copy-link button, a live badge when the device is on, and a one-click fit to the size the device reports.

  Links carry an access token, hidden until you ask for it — the QR code stays covered with it, so a window capture on stream does not put your address on air — copyable while covered and regenerable at any time. Serving to the network is a switch of its own, and the connection is read-only by protocol: a device paints what it is sent and cannot write anything back into your settings.

- **Invisible Dash Widget:** A windscreen projection that puts the numbers in your field of view instead of in a panel: the engine column and gear on the left, position and lap on the right, nothing in the middle. It can be drawn as a projection bloom or a hairline contour, a distance control tilts the strip into the scene, and the rev colours are the same ones the Race Dash uses. Shrinking it folds the strip into a compact layout, and the widget font scale now goes down to 0.4x on every widget.
- **Pit Service — Pit Approach Rail:** A guide along the pit lane showing how far you still have to the box, where the box is, and when to brake for it. The rail can sit inline or on either side of the widget, with its own warning distance, braking cues, and an option to reveal the pit panels automatically as you come up on pit entry.
- **Stream Chat — Scroll Keys:** The chat feed can be scrolled with a key or a wheel button, on the overlay and on remote screens alike, the way the standings table already could.
- **Stream Chat — Optional Idle Placeholder:** The “Waiting for messages…” line can be switched off, leaving the widget blank until something is actually said — for an overlay that sits on camera all session.
- **Standings — Any Number of Rows per Class:** The rows-per-class value in the grouped view is typed in freely instead of being picked from a short list.
- **Spanish:** The app is now available in Spanish, and the text drawn on the overlay's canvases is translated along with the rest of the interface.
- **FPS Impact Check:** A new maintenance tool measures what the overlay costs you in frames, using the sim's own frame counters rather than a guess, and the result can be exported.

### Changed

- **The Overlay Only Asks for What It Draws:** Telemetry is now sent per field, and a field is only sent while a widget in your layout actually reads it, only when it has changed, and only to the windows that draw widgets. The settings window no longer takes the full 60 Hz feed it never rendered. Nothing changes on screen; the app simply moves a fraction of the data it used to, which leaves more of your frame budget to the sim.

### Fixed

- **Refuel Amount Ignored the Fuel Already on Board:** Fixed the pit warning and the pit order recommending more fuel than the tank had room for — with 50 litres still in a 65-litre tank it would ask for the full amount needed rather than the 15 that would fit, and count it as one stop. The figure is now capped by the space actually left, and a fill that no longer fits in one go is counted as the extra stop it really is.
- **Sector Matrix Was Empty:** Fixed the sector matrix reading a telemetry field it never asked the backend for, so it rendered with nothing in it.
- **Track Map Recorded the Pit Lane:** Fixed a track shape being recorded from a lap through the pit lane, or from a shape started on pit exit, which bent the map away from the racing line.
- **Unnamed Windows in the Task Manager:** Fixed the overlay and the diagnostics HUD having no window title, which listed them as blank entries under the process in the Windows Task Manager. The overlay is now named after the monitor it covers.
- **Twitch Chat Kept Asking You to Sign In Again:** Fixed the Twitch session being dropped on a passing network error or an expired token, which signed you out mid-stream and asked you to authorize the app again. The session is now refreshed ahead of time and cleared only when Twitch itself revokes it.
- **New Settings Missing in Other Layouts:** Fixed widget settings shipped with an update reaching only the widgets in the layout you had open, so the same widget in another layout was left without them.
- **Missing Dividers in Settings:** Fixed grouped rows in the widget settings sharing one divider, so some settings ran into each other without a line between them.

## [0.21.0] — 2026-08-14

### Added

- **Coach Widget:** The driving coach leaves the Race Dash plate and becomes a widget of its own — a large advisory call on top and, optionally, a speed trace against your best lap underneath. The trace is coloured by the time you have gained or lost up to that point, so a braking point shows you what it actually cost rather than just that it was different. You can trace speed or the brake pedal, the two braking points are drawn as marks whose gap is the headline of the call row, and the coach now tells you why it is quiet instead of showing PACE when it has nothing to say.
- **Coach — Separate Dry and Wet Reference Laps:** Reference laps are stored per track, car and condition, so a wet session is coached against a wet lap instead of going silent. An optional DRY/WET marker in the footer shows which lap you are being measured against.
- **Coach — Corner Exit Calls:** Coming out of a corner the coach now judges you on the throttle rather than on speed, which lags the pedal by the length of the following straight — so a lazy exit is called while you can still do something about it. The call row can be switched between the available calls.
- **Pit Service Widget:** A new widget that reads the pit box state from the sim and, behind an explicit opt-in, sends the order back: fuel, tyres per corner, tyre compound where the car has a choice, windshield and fast repair. Auto mode works out the order for you — fuel on pit entry, tyres from the wear actually measured in the box. Keys are available for stepping the fuel order up and down, ordering the calculated amount, and standing auto mode down. It replaces the Chassis widget, whose wear, temperature and pressure readings all live in the tyre grid here.
- **Pit Service — Pit Exit Guidance:** A full-green **GO!** plate once you are past pit exit, the allowed speed window with a sweet-spot band on the pit plate, and auto mode ordering a fast repair when one is in hand.
- **Stream Chat Widget:** A new widget showing your Twitch or YouTube chat on the overlay, working with no sim running. Twitch is read anonymously; signing in is optional and adds viewer count, uptime and badge artwork. Adds an optional header, localized room modes (subscriber-only, followers-only, slow mode) and Twitch cheers. Chat sources are set once for the app, so one channel serves every layout.
- **Track Map — Per-Class Marker Shapes:** Cars are drawn with a different marker shape per car class, and cars can be hidden in qualifying so the map is not crowded by drivers you are not sharing the track with.
- **Standings — Scroll Indicators:** The table shows where you are in the field while scrolling, and the class arrows appear only in interact mode instead of sitting over the table all the time.
- **Standings — Grid Order Before the Green:** Before the race starts the table is ordered by the starting grid, and outside a race it follows the sim's official order. In practice and qualifying the Best column shows qualifying times.
- **Standings — Finished Cars:** A car that has taken the checkered flag is marked with a checkered flag badge and its OUT / PIT status is suppressed, so a finished car rolling back to the garage no longer reads as retired.
- **Standings — Results for Cars Out of the World:** Lap times, laps and positions now fall back to the official results when the sim clears the live values, retirements confirmed by the sim are flagged (with a setting to hide them), and the session incident limit is shown in the header.
- **Standings and Relative — TOW Badge:** A car being towed is marked with its own badge, which the plain OUT status could not tell apart from a garage exit.
- **Race Dash — New Plate Shape:** The plate is now a symmetric pill with matching rounded caps, your position number can be tinted by which band of the field you are in (P1, top 3, top 5, top 10, rest) with colours of your choice, and the pit box is drawn as a painted stretch of pit lane instead of a hairline.
- **Race Dash — Steering Trail Colour:** The steering marker's trail colour is now a setting.
- **Race Dash — Pit Limit Approach Cue:** The pit speed limit digit now ramps from amber to red as you approach the limit instead of jumping to its alert look only once you have already broken it.
- **Race Dash and Timer — Class Position:** In multiclass sessions both show your position within your class rather than the overall number.
- **Delta — Lap Flash and Delta Track:** Crossing the line flashes the lap with its delta, the readout is fixed-width so it stops jittering, and an auto-ranging delta gauge with scale labels was added.
- **Fuel — Rejected Laps on the Chart:** Laps thrown out of the consumption average are kept in the history, drawn grey and skipped by the trend line, and the axis now shows real lap numbers instead of shifting every time a lap was dropped.
- **Fuel — Green Laps Only:** Consumption now counts only real racing laps: refuelling is tracked and added back so a lap with a stop on it still yields a figure, and laps with an off-track, a caution or an impossible lap counter are rejected, as are laps far outside your recent spread. Every completed lap is logged with the reason it was dropped.
- **Fuel — Configurable Averaging Window:** Consumption can be averaged over all laps or any window from 3 to 100, and that window now drives every figure on the widget — average, min, max, laps left, the fuel at the finish, the refuel amount and both pit window edges.
- **Fuel — Redesigned Widget:** The summary leads the widget so the three numbers read in an apex glance, laps-to-empty folds into the consumption cells, and the pit warning shows one fill figure capped by tank capacity rather than an amount no real stop would ever take.
- **Weather — Iconed Stat Tiles:** The weather stats are now tiles with icons and magnitude bars, plus a wind bearing readout.
- **Input Trace — Stretch on Resize:** The chart stretches when the widget is resized by width, and scales from the corners.
- **Add Widgets from Edit Mode:** Widgets can be added to the active layout straight from the overlay's edit mode.
- **Engine and Sector Matrix Dividers:** Inset hairline dividers between cells.
- **Wheel and Button Box Bindings:** Every action that could be bound to a key can now be bound to a button on your wheel, button box, joystick or handbrake instead — read straight from the device, so it still works while iRacing has focus. Unplugging a device or moving it to another USB port keeps its bindings, and a device that is currently unplugged keeps its bindings too, shown greyed out until it comes back.
- **One Bindings Screen:** All keys and buttons now live in a single **Input bindings** section in Settings, grouped by widget, with a search box and a warning next to any binding used by more than one action. You can assign several keys or buttons to the same action.
- **Show and Hide Any Widget by Key:** Every widget can now be added to or removed from the current layout with a binding of its own.

### Changed

- **Chassis Widget Replaced:** The Chassis widget is gone; everything it showed — per-corner wear, temperatures and pressures — is in the Pit Service widget's tyre grid, next to the order those numbers are used to decide.
- **Coach Moved Out of the Race Dash:** The coach tab is no longer part of the Race Dash, which narrows accordingly. If you had the tab switched on, a Coach widget is added to your layout in its place.
- **Tyre Wear Away From the Box:** The sim only measures tyre wear once per stop, so the Pit Service widget dims those numbers when you are not in the box instead of presenting last stop's tread as a live reading.
- **Bindings No Longer Belong to a Layout:** Keys used to be stored per layout, so switching layouts silently changed them and the same key had to be entered again in every layout. They are now app-wide — set once, and they work everywhere. Because of that, widget keys you had set before are not carried over: the same key meant different things in different layouts, and there is no honest way to pick a winner. Drag, interact and hide-all keep working on F9, F8 and F10; anything else takes a moment to set again on the new **Input bindings** screen, where you can now give one action several keys and wheel buttons at once.
- A binding for a widget that isn't in the current layout now does nothing instead of firing invisibly in the background.
- **Your Settings File Is No Longer Thrown Away:** If Marble Trace can't read your settings — because they were saved by a newer version, or the file got damaged — it now leaves the file exactly as it is and tells you what happened, instead of quietly deleting it and starting from scratch. A copy of your old settings is also kept alongside them whenever an update converts them to a new format.

### Fixed

- **Keys Missing After Updating:** Actions you had never customised could end up with no key at all after an update, because your settings file only listed the keys you had changed by hand. Only your own changes are stored now, and everything else follows whatever the current version ships — so new actions arrive with their keys already working, and a key you deliberately cleared stays cleared.
- **A Towed Car Kept the Lead:** Fixed a car being recovered by the tow truck holding its place in the live order until a start/finish crossing that never came. Towed cars are now ranked by how far around the lap they were picked up, so the lead passes over as soon as the field drives past that point. The P1 label on the track map had the same problem and now follows the live order too.
- **Gap Was Always to the Overall Leader:** Fixed the gap column measuring against the overall leader in the class views of a multiclass race — it is now measured against the leader of the class you are looking at.
- **Input Trace History Half as Long as Set:** Fixed the input trace recording two samples per telemetry frame, which made the graph cover half the number of seconds configured.
- **Pit Window a Lap Early:** Fixed the fuel widget's pit window ignoring how far around the current lap you already were, so both edges sat up to a full lap early and crept further out as the lap ran on.
- **Fuel Column Said "AVG 10":** Fixed the consumption column always being captioned as a ten-lap average regardless of the averaging window actually in force.
- **Layout Background Images Overwriting Each Other:** Fixed background images for different monitors and layouts being saved under the same file name, so one could replace another.

## [0.20.0] — 2026-07-29

### Added

- **Live Track Positions:** The standings and relative widgets can now order drivers by where they actually are on track right now, instead of waiting for the sim to update the official order at the start/finish line. Cars in the pits, the garage or being towed keep their official position, so a car sitting in its box no longer creeps up the table.
- **Live / Official Positions Toggle:** Every widget that shows a position number — standings, relative, race dash and timer — now has its own switch between the live track order and the official order from the sim, so you can use live order in the table and official order on your dash if you prefer.
- **Overtake Arrows:** When someone gains or loses places, a large arrow appears next to their row and the row slides to its new spot with a smooth animation, so you can see the move happen rather than just noticing a different number.
- **Drivers Ahead and Behind You:** A new standings setting lets you show a chosen number of drivers directly ahead of and behind you, instead of only the top of the field, so your own battle is always on screen.
- **Rows Per Class in Grouped View:** In the grouped multi-class view you can now limit how many drivers are shown for each class, keeping the widget compact in big fields.
- **Your Own Class First:** In multi-class races your class is now listed first in both the grouped and the class-cycling views, so you never have to look past other classes to find yourself.
- **Scrollable Standings Table:** The standings table can now be scrolled through the whole field instead of showing a fixed slice, and it returns to its normal view by itself after a few seconds of no input.
- **Interact Mode:** A new mode lets your mouse reach the overlay — scrolling the standings, pressing buttons — without unlocking widget dragging. It is bound to **F8** by default, works either as a toggle or hold-to-use, and switches itself off after 15 seconds so the mouse goes back to the game. (Widget editing stays on **F9**.)
- **Standings Hotkeys:** You can assign your own keys for switching the view mode, stepping to the previous or next class, and scrolling the table up and down, so the standings can be operated from the wheel without touching the mouse.
- **Multi-Monitor Overlay:** The overlay now covers all of your screens at once instead of living on a single chosen monitor. Each layout remembers which screens it uses, and you can add or remove screens from the layout toolbar.
- **Drag Widgets Between Monitors:** Widgets can be dragged straight across a screen edge onto the neighbouring monitor, and the layout editor can either show all your screens at once for moving things around or zoom into a single screen for detail work. Each monitor can have its own background image, and everything follows along if you rearrange your displays in Windows. Existing layouts are carried over automatically.
- **Session Clock in the Standings Header:** The standings header can now show the remaining session time, with a toggle to hide it.
- **Car Class Badges from the Sim:** Class badges now come from the sim itself instead of being guessed from the car name, so every car in a class carries the same badge (`GT3`) rather than a different one per manufacturer. AI and hosted races, where the sim leaves the class name empty, are handled too.
- **Track Map — Zoom on Your Car:** A new zoomed view keeps your car centered on the track map so nearby traffic is easier to read.
- **Track Map — Heading-Up Rotation:** An optional mode rotates the zoomed map with you, so the direction you are driving is always up.
- **Fuel — Next Pit Stop Forecast:** The fuel widget now tells you which lap you are due to pit on before the pit window even opens.
- **Fuel — Consumption Columns:** Optional extra columns show your fuel consumption figures, and the widget rearranges its grid to fit whichever ones you turn on.
- **Race Dash — Steering Marker:** An optional dot orbits the gear ring exactly like a marker taped to your real wheel — 90 degrees of steering is 90 degrees of orbit — with a trail showing how far you have wound the wheel.
- **Steering Lock in App Settings:** Your wheel's steering lock is now set once on the general settings page instead of separately per widget, and is applied everywhere it is needed. Your existing value is carried over.
- **Race Dash — RPM Comb:** The gear ring can now show a comb-style RPM scale around it.
- **Race Dash — Shift Zones on the Ring:** The ring is now printed in three zones — normal, shift and blink — so the moment the color changes matches a marked edge instead of happening at an invisible point.
- **Pace Car:** The pace car is now recognised and marked with its own indicator in the flags, track map and relative widgets, and there is a setting for whether it should still be shown while it sits in the pits.

### Fixed

- **Blue Flag at the Start:** Fixed the blue flag from the pace lap staying lit alongside the green flag when the race starts. Green now takes priority.
- **iRating Estimate Before the Start:** Fixed the ± iRating column showing a gain nobody had made while the field was still loading onto the grid — it now stays empty until the green flag, and is based on your position within your own class.
- **Track Map Empty on Startup:** Fixed the track map showing a stuck recording overlay instead of the shape it had already saved for that track.
- **Layout Editor Preview:** Previewing a layout in the editor no longer changes what is actually shown on the overlay.
- **Wrong "Layout Switched" Notification:** Fixed the layout-switch message appearing when simply closing the layout editor, even though nothing had switched.
- **Widget Defaults on the Preview Page:** Fixed settings changed on the widget preview page not being saved.
- **Cut-Off Button Labels:** Fixed some buttons showing truncated text in other languages.
- **Relative and Standings Disagreeing:** Fixed the relative widget showing a different position number than the standings table for the same driver.
- **Overlay Stability:** Fixed several internal issues that could cause glitches over long sessions, including leftover background work left behind by every widget preview, and the input trace graph drifting out of sync with its bars.

## [0.19.0] — 2026-07-18

### Added

- **RaceDash Widget:** A brand new dashboard widget replacing the old Speed widget, combining your speed, position, lap, pit status, RPM, and a driving coach into one polished display. The coach compares your driving to a saved reference lap and gives you real-time brake and throttle guidance, including an early "get ready to brake" warning before each braking zone.
- **RPM Lights Widget:** The RPM lights, previously part of the Speed widget, are now their own standalone widget, and light up and blink the entire LED bar when you hit your shift point.
- **Auto-Switch Layouts:** Widget layouts can now automatically switch based on what you're doing in the sim — practice, qualifying, race, or sitting in the garage — with an on-screen notification when a switch happens.
- **Independent Text Size:** A new setting lets you scale widget text size on its own, separate from the widget's overall size, so shrinking a widget no longer forces smaller text.
- **Multi-Language Support:** The main app window is now available in English, Russian, and Chinese, with an option to follow your system language automatically.
- **Launch Minimized:** You can now set the app to start minimized instead of opening its window every time.
- **Radar Distance Labels Toggle:** Added a setting to hide distance labels in the radar bar and proximity radar for a cleaner look.
- **Activity Log File:** The app now keeps a log file on disk with startup and settings details, making it much easier to diagnose problems.

### Changed

- **Widget Selection & Resizing Polish:** Selecting and resizing widgets feels smoother now, with a visible highlight on resize handles and a selection outline that always stays on top.
- **Smarter Settings Recovery:** If your saved settings are missing pieces or slightly out of date, the app now fills in the gaps intelligently instead of resetting things it doesn't need to.

### Fixed

- **Reconnect Spam:** Fixed the app repeatedly trying to reconnect while sitting in the online lobby.
- **Input Trace Glitches:** Fixed the input trace graph clipping at the very top and bottom, and fixed data getting dropped when toggling channels on and off.
- **Widget Snapping Accuracy:** Fixed widgets snapping to the wrong position on some widgets and monitor setups.
- **Status Flicker:** Fixed the status indicator flickering and showing the wrong waiting state between sessions.

## [0.18.0] — 2026-07-01

### Added

- **Layouts:** You can now save, load, rename, and delete complete widget setups as named layouts, so you can quickly switch between different arrangements for different needs.
- **Layout Editor:** A brand new visual editor lets you arrange, resize, and preview your widgets directly on the overlay, making it much easier to build the exact setup you want.
- **Widget Preview:** While editing a layout, widgets now show a live preview of how they'll actually look, so you can fine-tune everything before saving.
- **Engine Panel Widget:** A new widget showing key engine information at a glance.

### Changed

- **Speed Widget Overhaul:** The speed widget has been redesigned. It now shows clear pit stop status, along with your current race position and lap number, right alongside your speed.
- **Visual Polish Everywhere:** Lots of small visual improvements across the app — refreshed weather icons and temperature display, better contrast on safety rating badges, cleaner widget backgrounds, a redesigned DQ flag and DNF badge, and general spacing and badge touch-ups in the standings and relative widgets.

### Fixed

- **Track Map Recording:** Fixed the track map sometimes re-recording a track that was already saved, and made sure recording resets correctly across windows, with buttons disabled when no track is loaded.
- **Delta Widget Flicker:** Fixed the delta widget briefly disappearing due to momentary data glitches.
- **Title Bar Dragging:** Fixed spots along the window title bar where dragging the window didn't work.

## [0.17.0] — 2026-06-19

### Added

- **Drag Toolbar (Overlay):** In edit mode, a floating toolbar now appears near each widget — snap it to common positions or open its settings panel directly from the overlay without switching to the main window.

### Changed

- **LED Flags — Flag Matrix Animations:** The LED flags widget now features a fully animated flag matrix with two display variants — split and single.
- **Standings & Relative — Visual Polish:** Class color is now shown next to the position number, columns have been reordered for better readability, and the player's row now has a subtle gradient highlight.
- **Fuel Widget — Redesign:** The fuel widget has been rebuilt from scratch with a stats row, a laps bracket section, and the unit label moved into the header for a cleaner layout.
- **Timer Widget — Session Header Colors:** The session type header is now color-coded to help you instantly identify the current session. End-of-session detection has also been fixed on checkered flag.
- **Qualifying Start Positions:** Start positions for qualifying sessions now prefer the actual qualifying result over live race position, giving more accurate grid order in the standings.
- **Track Settings Storage:** Track rotation preferences are now stored in a dedicated `track-settings.json` file, separating them from the main settings and making the data structure cleaner.

### Fixed

- **LED Flags — Auto-Hide:** Removed CSS overrides that were preventing the LED flags widget from hiding correctly when auto-hide was active.
- **Standings — Zero Position Fallback:** Fixed a case where drivers could show position 0; the widget now correctly falls back to their start position.
- **Track Map — Shape After Hide:** Fixed an issue where the track map shape would disappear after toggling the "hide all widgets" option and re-enabling it.

## [0.16.0] — 2026-06-07

### Added

- **Overlay Monitor Selection:** You can now choose which monitor displays the overlay in the app settings — essential for multi-monitor setups.
- **Separate License and iRating Columns (Standings & Relative):** The license badge and iRating are now displayed in separate columns, making the tables easier to read at a glance.
- **Reset Settings Button:** Added a button to reset all widget settings back to their defaults in case something goes wrong or you want a fresh start.

### Changed

- **Simplified Widget Background Settings:** Background color is now a single setting instead of two — less clutter, same result.
- **PRED Always Uses Personal Best:** The predicted lap time (PRED) in the Sector Matrix widget now always compares against your personal best — no extra configuration needed.
- **Smart Table Width Adjustment (Standings & Relative):** When you toggle columns on or off, the widget automatically resizes to fit the visible content — font size and row height stay the same.
- **Updated app background animation.**

### Fixed

- **Accurate Lap Tracking:** Fixed an issue where the Delta widget and lap log could lag one lap behind and show duplicate times at the start of a session.
- **Fuel Reset on Disconnect:** Fuel calculations and predictions now correctly reset when iRacing disconnects, preventing stale data from appearing at the start of a new session.
- **Delta Widget Alignment:** Fixed text offset for delta time and lap time display.

## [0.15.0] — 2026-05-31

### Added

- **ABS Active Indicator (Input Trace Widget):** The brake bar and the brake trace line in the graph now dynamically change to a customizable ABS active color when ABS is triggered, helping you visually monitor and analyze wheel lockups in real-time.
- **Steering Wheel (Input Trace Widget):** Added display of steering wheel position, as well as a line on the graph.
- **Interactive Track Rotation (Track Map Widget):** Rotate the track map by 90-degree increments in edit mode, with orientation preferences saved per track.
- **Multi-Class View Mode (Standings Widget):** Group drivers by their vehicle class rather than overall position in multi-class races, complete with beautiful class headers.
- **Pit Lane State Tracking (Standings & Relative):** Real-time tracking and styling for `PIT IN` and `PIT EXIT` states for each driver in the standings and relative tables.
- **Track Wetness & Weather Tracking:** Real-time track wetness tracking, adding humidity, wind, and wetness details to the standings footer and weather widgets, including dynamic temperature-based color indicators.

### Changed

- **Player and Leader Markers (Track Map Widget):** Replaced basic text tags with custom inline SVGs for the player (featuring a dynamic glow effect) and class leaders (featuring a matching class-colored crown).
- **Modernized Badge Designs:** Redesigned safety license displays into clean two-part pill badges and streamlined iRating displays by removing borders and backgrounds.
- **Redesigned Standings Header & Footer:** Moved player pitstops and weather temperatures to a new dark-themed footer, freeing up header space for new stats like Strength of Field (SOF), Drivers, Incidents (INC), and Pit counters with dynamic, warning-colored icons.
- **Adaptive Car Numbers:** Car number text inside dot markers automatically flips its color to maximize contrast and readability against the background.
- **Streamlined Graph Settings (Input Trace Widget):** Replaced the old layout options with per-channel toggles (`showTrace` and `showSteering`), allowing the graph area to naturally resize and reclaim empty screen space when disabled.
- **Polished Timer & G-Meter Widgets:** Right-aligned simulator dates in the Timer widget, added subtle divider lines, and resized the G-Meter labels slightly to prevent text clipping at the borders.

### Fixed

- **Perfect Track Recorder Loops:** The track recorder now automatically trims overlapping points and applies drift correction when a lap is completed, resolving squiggly or distorted start/finish lines.
- **Robust Pit Lane Detection (Track Map Widget):** Fixed an issue where driving parallel to the start/finish line in the pits would accidentally trigger a new recording or lap, by combining vehicle telemetry with track surface status.
- **Text Clipping (Delta Widget):** Optimized line-height and centering to prevent vertical and horizontal text clipping in the Delta HUD.
- **Wasted Column Space (Relative Widget):** Flags and pit badges are now embedded directly in the driver name cell, saving precious screen width.
- **Smooth Track Map Rendering:** Moved track data to reference objects to avoid unnecessary re-renders, preventing micro-stutters and stale state calculations.
- **Accurate Lap Deficits (Standings Widget):** Lapped driver gaps (e.g. +1 L, +2 L) are now computed using high-precision continuous track coordinates.
- **Graceful Weather Fallbacks:** The weather widget now handles missing telemetry robustly, showing clear placeholders (`--`) instead of falling back to incorrect default values like "DRY".

## [0.14.0] — 2026-05-28

### Added

- **Accurate Radar Proximity:** The selected car length setting is now synchronized and used directly in distance calculations for highly accurate proximity alerts.

### Changed

- **Clean Borderless Fullscreen:** Rebuilt the screen overlay so it perfectly matches your monitor size. This permanently resolves the Windows bug where thin colored borders appeared around the transparent screen when clicking outside the app.
- **Class-Specific Positions:** In the Relative widget, driver positions are now shown within their own vehicle class rather than the overall race standings. This makes it much easier to track direct competitors in multi-class sessions.
- **Official Class Colors:** Mapped all vehicle class telemetry colors to match the official iRacing class colors.
- **Simplified Radar Settings:** Removed redundant and confusing options. The radar bar widget now automatically shows the active side only when active.
- **Improved Radar Positioning:** Both side bars remain visible in Edit Mode (F9), making them easy to position on your screen.
- **Cleaned Up Relative UI:** Removed the trend (pace change) icon to reduce visual clutter and improve app performance.
- **Polished Layouts & Text Spacing:**
  - Expanded the default width of Standings and Relative widgets to prevent long driver names and car labels from wrapping onto multiple lines.
  - Reduced column spacing in Standings to make the data more compact and readable.
  - Aligned class badge and safety rating badge heights for a consistent look.
  - Reduced the default width of the Delta widget to 150px for a cleaner, less distracting HUD.

### Fixed

- **Phantom Radar Alerts:** Fixed an issue where the radar would occasionally show red proximity indicators when no car was nearby.
- **Lap Timer Updates:** Fixed an issue where the app could miss lap time updates when recovering from negative telemetry values.

## [0.13.0] — 2026-05-27

### Added

- **Delta HUD Widget (`DeltaWidget`):** Brand new widget replacing the old "Lap Delta". Shows live delta time to a reference lap (best, optimal, etc.) with custom color coding and a full screen flash on lap completion.
- **Sector Matrix Widget (`SectorMatrixWidget`):** Brand new widget replacing the old "Lap Times". Provides a comprehensive sector grid showing current, best, and session sector times, color-coded based on personal improvement (green) or session best (purple). Features a progress bar for the current sector and overall lap.
- **Lap Log Widget (`LapLogWidget`):** Brand new widget showing a history log of recent laps, flags, and delta times.
- **RootStore & React Context Architecture:** Replaced singleton store exports with a centralized `RootStore` architecture provided through React Context, improving testability, Storybook isolation, and resource management (adds proper cleanups/disposes to prevent memory leaks).
- **Centralized Design System:** Introduced dedicated design tokens (`_sys-tokens.scss`, `_widget-tokens.scss`, `_opacity.scss`) for colors, opacity, and layout spacing to ensure UI consistency.
- **Auto-Hide System (`widgetAutoHideStore`):** Added a global auto-hide manager and `useWidgetAutoHide` hook to handle smooth, delayed widget hiding across multiple widgets (e.g. Radars, Flags).

### Changed

- **MobX Reactivity Overhaul:** Full transition to the observer pattern. Cleaned up widget rendering by moving store subscriptions from root components down to individual leaf/sub-components (preventing unnecessary 60Hz re-renders).
- **Weather Widget Redesign:** Extracted into `ForecastBlock`, `StatsGrid`, and `WindCompass` (with observer subcomponents `RotatingRing` and `WindArrow`). Wind unit scales correctly, and the layout is redesigned to a 2x2 grid.
- **G-Meter Optimization:** Decomposed into static rings (`GMeterRings`) and high-frequency trace (`GMeterTrace`) canvas layers for exceptional performance and CPU/GPU overhead reduction.
- **Input Trace Redesign:** Removed horizontal bar mode, decomposed into independent observer components, and moved smoothing and circular buffer logic out of the root container.
- **Chassis Widget Cleanup:** Decomposed tire and suspension stats into subcomponents (`TireWearCell`, `TireTempCell`, etc.) and moved telemetry reads to individual leaf nodes.
- **Rating Badge Update:** The `RatingBadge` component now displays the license letter alongside the safety rating (e.g., A 4.99).

### Fixed

- **Diode Colors & Timer Reset:** Fixed LedFlag diode colors and auto-hide timer resets.
- **Layout & Clipping Fixes:** Fixed canvas/compass clipping issues on resize.

## [0.12.0] — 2026-05-18

### Added

- **Release Notes Modal:** When a new version is available, a modal now shows the full release notes so you know exactly what's changed before updating.
- **Analytics:** Added privacy-first anonymous analytics via Aptabase — only a single `app_started` event is tracked to help understand how many people use the app. No personal data is collected.

## [0.11.0] — 2026-05-17

### Added

- **Border Color:** You can now set a custom border color for each widget.

### Changed

- **Speed Widget — Full Redesign:** Completely rebuilt with a new RPM bar, shift and blink thresholds, and updated visuals for gear, speed, pit limiter, and engine info. Now uses more accurate telemetry data from the car for RPM thresholds and shift points.
- **Track Map:** Removed the class legend and sector times strip to reduce clutter.
- **Standings:** Column names are now written out in full; gap shows a placeholder when no data is available.
- **Widgets scale properly now:** All widgets resize more cleanly — fonts, spacing, and elements stay proportional no matter what size you drag the widget to.
- **Widget Settings:** Internal structure was reorganized — a settings reset may be needed in rare cases after updating.

### Fixed

- Various layout and scaling issues across multiple widgets.

## [0.10.1] — 2026-05-12

### Fixed

- **Chassis Widget:** Fixed an issue where widget settings might not be saved or reset, causing the widget to not work.

## [0.10.0] — 2026-05-11

### Added

- **Smart Visibility:** Implemented a 3s telemetry timeout that hides widgets when data stops, while keeping the background connection to iRacing active.

### Changed

- **Performance Engine:** Implemented GPU layer promotion and event bundling to significantly reduce CPU overhead and eliminate micro-stutters.
- **Optimized Telemetry:** The Rust backend now skips empty telemetry bundles, reducing unnecessary IPC traffic.
- **Core Refactoring:** Comprehensive update of the internal architecture for better stability and faster state synchronization.
- **Fuel Widget (Major Overhaul):**
  - **Visual Redesign:** Complete refresh for better readability and style consistency across all components.
  - **Pit Strategy Estimation:** Now calculates total fuel needed, required number of stops, and recommended "Equal Split" amounts for better strategy planning.
  - **Dynamic Color Logic:** The "LAPS LEFT" card background now dynamically reacts to your custom low-fuel warning threshold.
  - **Smarter Fuel Chart:** Added dynamic bar widths and adaptive X-axis labels; fixed data slicing and history freezing issues between sessions.
  - **Strategic Clarity:** "EST. FINISH" now uses neutral coloring for deficits to reduce strategic noise, turning green only when a finish is confirmed.
- **Standardized Styling:** Unified border styles, padding, and font sizes across all widget information cards.

### Fixed

- **Startup Polish:** Eliminated the brief transparent window flash or flicker during application startup.
- **Weather Widget:** Fixed cardinal direction labels (N, S, E, W) to remain upright and readable even when the compass rotates.
- **UI Constraints:** Fixed an issue where the pit panel could extend beyond its borders or overlap other elements.
- **Stability:** Fixed potential crashes when resizing widgets to extremely small dimensions.

## [0.9.0] — 2026-05-09

### Added

- **G-Meter Widget:** A brand-new widget to track your longitudinal and lateral G-forces. It includes peak force markers and a clean, high-performance interface.
- **Estimated Lap Time:** The Lap Times widget now shows a "PRED" row, predicting your current lap time based on your live delta.
- **Update Notifications:** You will now see an alert at the top of the main window when a new version of Marble Trace is available, with a convenient update button.

### Improved

- **Smooth Performance:** Significant internal optimizations to ensure widgets update smoothly at high refresh rates without stuttering or high CPU usage.
- **Clarity in Settings:** We've renamed several widgets to be more intuitive and added helpful descriptions to the settings switches so you know exactly what each toggle does.
- **Enhanced G-Meter:** Refined the G-Meter design with better label positioning and more accurate peak reset behavior.
- **Better Drag Mode:** Drag Mode state is now perfectly synchronized across all windows.
- **Documentation:** A major update to our documentation with new screenshots and detailed descriptions of all available widgets.

### Fixed

- **Layout Fixes:** Resolved an issue where some horizontal widget layouts were too narrow.
- **Lap Timing:** Improved the reliability of "Best Lap" detection and validation.
- **Stability:** Various internal fixes to improve overall app stability and data synchronization.

## [0.8.0] — 2026-05-08

### Added

- **Sidebar:** GitHub and Discord links in the sidebar footer

### Changed

- **Standings:** Lap number value highlighted with primary color
- **Fuel Chart:** Simplified chart — only average line and top boundary line visible, all labels removed
- **App Settings:** Refactored to a single observable settings object as the source of truth

### Fixed

- **Timer Widget:** Estimate total laps as `currentLap + ceil(remaining / leaderBestLap)` for unlimited (laps-based) sessions
- **Lap Count:** Accurate lap display in Timer widget and Standings header
- **Sidebar:** Replaced deprecated `lucide-react` `Github` icon with a custom SVG component
