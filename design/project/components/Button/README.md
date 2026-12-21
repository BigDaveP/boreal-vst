# Button

Text buttons for actions in menus, dialogs and the top bar; never for audio parameters (those are knobs, toggles or footswitches).

- **Primary** (`ember-500` fill, `on-ember` text): one per view at most: *Save preset*, *Load*.
- **Secondary** (`bg-300`, `line-control` border): everything else.
- **Ghost**: dismissive actions (*Cancel*), toolbar icons.
- **Icon**: square, `hit-min` (28px), always with an `aria-label`.

Sentence case, verb first, style `button`. Radius `radius-sm`. Focus: 2px `ember-500` outline, 2px offset.
