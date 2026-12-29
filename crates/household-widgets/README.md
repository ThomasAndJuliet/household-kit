# household-widgets

The household apps' shared libcosmic widgets. Juliet, 24 Oct 2026: "use shared code as shared UI component code to prevent having to maintain multiple versions of the same code and having inconsistent UI".

**The rule:** shared UI behaviour lives here, including generic controls and
layout used initially by one app. App-specific content and actions stay in the
app. A first consumer exercises the shared abstraction; it does not make a
generic menu, list or hover policy app-specific.

What goes where (household-ui `RULES.md`, memory `shared-ui-code`):

| Kind of code | Where |
| --- | --- |
| A widget, or anything with libcosmic types | here |
| Plain colour maths, no libcosmic types | household-kit's `household-tones` |
| A small bug fix in libcosmic | the household fork, ThomasAndJuliet/libcosmic |
| Drawing only one app does (the terminal grid, an editor's syntax) | that app |

## What is here

The muted switch, rule 6: a switch that is on uses the muted accent ("yes use the muted accent for them all", Juliet, 30 Oct). It is the kit's own widget on iced (`src/switch.rs`, whose documentation says what every press and key does); its other colours are the rules libcosmic's toggler has. It takes the keyboard's focus and shows the household outline on its track.

| Call | Is |
| --- | --- |
| `switch(on, message)` | a switch, a toggle high and twice as wide (`spacing::toggle_height()`: 52 by 26 px at the default interface size); `message` gets the new state |
| `switch_maybe(on, Some(message))` | the same, disabled with `None` |
| `toggler(on)` | the same with options: a label before the switch, a width; e.g. `toggler(on).label(label).on_toggle(message)` |
| `item.switch(on, message)`, `item.switch_maybe(on, message)` | libcosmic's `settings::item::builder(title).toggler(..)` and `.toggler_maybe(..)`, the whole row clickable; import `household_widgets::SwitchItem` |
| `muted_colours(&theme)` | the muted accent and the colour of text and icons on it |

### Views

A view is what an app writes for a window or a pane: a tree of parts, and a
list of stages. A part is a component (a label, a switch, a component of the
app's own) or a container of parts (`row`, `column`, `wrap`, `frame`, a
scroller). A container is given its `Kind`, and the kind decides its inset and
the gap between its parts, so a view writes no spaces. A stage is one
arrangement of the whole view, and the window shows the first that fits the
room it has.

```rust
use cosmic::Element;
use household_widgets::settings::{SettingRow, SettingsSection};
use household_widgets::view::{IntoPart, Kind, Label, Level, Part, Switch, column, scroller, stages};

#[derive(Clone)]
enum Message {
    Thicken(bool),
}

fn view(thicken: bool) -> Element<'static, Message> {
    let text = SettingsSection::new("text", "Text").rows([(
        "thicken",
        SettingRow::new("Thicken text", Switch::new(thicken, Message::Thicken(!thicken)))
            .description("Draws text a little heavier."),
    )]);
    let page: Part<Message> = column(
        Kind::Page,
        [Label::new("Settings").tooltip("How this app looks"), text.into()],
    );
    stages(
        [page.clone().at(Level::Preferred)],
        scroller(page).into_part().at(Level::AllPermitted),
    )
    .into()
}
```

- A component of the app's own is a value that derives `Value` and one function
  that draws it (`view::Leaf`). `view::check` tests that its size depends on
  its value alone.
- `settings` has the Settings components. A `SettingRow` puts its title, its
  description, its control and a preview beside or under one another by the
  room it has. A `SettingsSection` is a heading over a card of rows.
- `.tooltip("...")` gives any part a tip, shown on the window's one information
  card. For that the app mounts the window's view through
  `window::WindowUi::mount`, as it does for menus. A one-line label that is
  cut shows its whole text there without being asked.
- `View::shown` gives the box of every named part and `View::problems` the
  mistakes in a view, both for tests.

`layout` is the module underneath: parts as closures over iced elements, with
their measurements. The kit's own components are made with it, and so are the
callers that take a `layout::Child` (`form`, `panel_layout`, `popup`) and
applications written before `view`. A new view is written with `view`.

### Form controls

- `Dropdown::new(labels, selected, on)` opens its list in the window's one menu chain (Menus, below). The caller supplies the choices, the selected index, and the selection message; nothing else in the app has to do with its list. In a view it is a component like any other, named as every part is; in a native view it is made an element, and given a name there (`.element(name)`). Choices can carry icons, and an explicit reveal row can show more choices in the same open list. The trigger uses libcosmic's pick-list styling; it is a control, `spacing::control_height()` tall (the Interface line and 12: 32, 34 and 36 at the three interface sizes), with `SPACE_XXS` at its sides and its caret `SPACE_XXXS` from the edge. It is deliberately not a `Button`. Its text is the `Interface` style and follows the interface size, and its own width is what its widest choice needs, asked when it is laid out; `Dropdown::preferred_width` and `trigger_width` say that width for aligned fields.
- `segmented_control` uses libcosmic's native single-selection control with the household muted accent and a semibold label on the selected part. It is a toggle, `spacing::toggle_height()` tall (the Interface line and 6: 26, 28 and 30 at the three interface sizes), and draws its outline inside its own edge round the parts; its own width is its parts and that outline. The caller supplies choices, activation messages, and any disabled reasons. Hovering a choice shows its reason. Alt+H on the focused bar shows the reasons for its unavailable choices. A form can pass a common segment width to line up multiple controls.
- `outlined_list` lays out caller-supplied rows or empty content with the standard field border. Its invalid state changes the border and lightly tints the list. The caller owns row actions and any message explaining the error.

The shared tooltip functions own the 320 px wrap limit, the bubble's padding, bounded
bubble, cursor-following link bubble, and stable widget shape when a bubble is
hidden. An app supplies its body-text element to `tooltip_with`, and can use
`tooltip_unless` when a menu or list covers the bubble.

`Button<M>` (module `button`) is the one button for every action look:
`ButtonLook::{Primary, Secondary, Tertiary, Destructive, TertiaryDestructive,
Icon, Plain}`. Every labelled look has the same box, a control tall (`spacing::control_height()`) with
`SPACE_S` at each side, and a whole-pixel width measured in its largest state
(`other_labels` for a label that changes with state); only the paint differs.
A disabled button (no message) is faded. `button::label_width` measures a
button without a renderer, in the label's own font and shaping, so a parent
can size a row before drawing it; it equals `Button::natural_width`. A label given less room than it needs ends in an ellipsis
and shows its full text in a tooltip, only while it is cut. `.compact(true)`
and the Icon look are the control-high square; `.fill_colours(..)` gives a filled
look an app's own colours (a window behind others). Borders, and the
household keyboard-target outline for focus, are drawn inside the button's
edge and take no layout room.

A button is pressed where the pointer went down on it and comes up on it, and
by Space or Enter while it has the focus, once however long the key is held; a
key with a modifier is the application's. A button disabled while it has the
focus keeps it until the focus leaves, so a button that disables itself does
not lose the keyboard's place; otherwise Tab passes a disabled one. To
assistive technology a button is one node with its name, and one that is told
`.selected(..)`, either way, says whether it is on.

`SplitButton<M, R>` joins a button's action to a menu opener in one pill of
the same look, with a divider between the parts. The menu part is a trigger of
the window's menu chain, so its menu opens below it; pointer on it lights the
whole pill, and the whole pill is drawn pressed while the menu is open.

`spacing` holds the padding system and the one scale of space it is made of:
six steps in pixels, `SPACE_XXXS` 4, `SPACE_XXS` 8, `SPACE_XS` 12, `SPACE_S` 16,
`SPACE_M` 24 and `SPACE_L` 32, named as the design library names them. A
container picks a `spacing::Kind`, whose `inset()` and `gap()` are steps of
that scale; children set no space. There is no density mode (Juliet, 27 Nov
2026): a tighter place or a roomier one is another kind, and the desktop's
Density setting changes nothing the kit lays out itself. Nothing in the kit
takes a space from the theme, and Clippy refuses it (`clippy.toml`); a widget of
the toolkit's that the kit still holds takes the desktop's steps inside itself
until the kit has its own, so the sizes kept between layouts are kept under
those steps and measured again when the setting changes. A toolbar's buttons touch (`Kind::Toolbar` gap 0) and its groups are
`SPACE_M` apart. Heights follow the line of the interface's text: `control_height()` is that line and 12, `toggle_height()` that line and 6 (32 and 26 at the default interface size, 34 and 28 at 16, 36 and 30 at 18).

`Level<M>`
aligns the control of a native settings row with the row's first two text
lines: a label's line is the `Interface` style's and a description's the
`Caption` style's, read during layout, so a changed interface size takes
effect. It is for a native row given to it directly; a part of a layout is
levelled by its plan (`Child::map_view`, below).

`menu::Menu<M>` holds resolved menu rows, with app messages, icon handles,
shortcuts, marks, disabled reasons and an optional `detail` line under a row's
label (`MenuItem::new(label, message).detail(text)`). `Menu::more(label, rest)`
adds a "show the rest" row, drawn as a Tertiary action, that reveals `rest` in
its place without closing or widening the menu (the surface needs
`MenuSurface::disclosures`). The app supplies the function that finds its
bundled mark icons (`menu::FindIcon`); a menu's words are in the styles of the type scale (`TextStyle`:
a label and a shortcut in Interface, a chosen row, an open branch and "show
the rest" in Interface emphasised, a `detail` line in Caption) and follow the
interface size, so an app gives no text constructor. `width()` includes
submenus and measures in those styles; `map()` adapts messages without
rebuilding menu metadata. `MenuRow` also supplies the row contents and
measured width for native menu-bar adapters.

### Responsive labelled forms

`form::fields(fields, label_width)` keeps a common label column while the
controls fit beside it. At a narrower width it places labels above their
controls. It tries preferred controls first, then allows the stacked form to
use the controls' mild alternatives. Pass a prepared `layout::Child` to
`Field::new`, and attach help or validation beneath it with `.supporting()`.
Editable controls keep their value and native widget ID in the caller.

Wrap the native `segmented_control::view` in `layout::child` to use it as
a field. The wrapper can give it a narrower width floor at the mild level
if the bar's native text ellipsis is appropriate at that width. Set the
floor for the form's choices and expected labels.

```rust,ignore
use cosmic::iced::Length;
use cosmic::widget;
use household_widgets::{form, layout, segmented_control};

let machines = layout::child(move |_| {
    segmented_control::view(
        vec![
            segmented_control::Choice {
                label: local_label.clone(),
                icon: None,
                message: Some(Message::PickMachine(Local)),
                tip: None,
            },
            segmented_control::Choice {
                label: remote_label.clone(),
                icon: None,
                message: remote_action.clone(),
                tip: remote_tip.clone(),
            },
        ],
        Some(selected_index),
        None,
        false,
    )
})
.minimum_width(|level, preferred| match level {
    layout::Level::Preferred => preferred.width,
    _ => preferred.width.min(180.0),
});

let path = layout::child(move |_| {
    widget::text_input(path_placeholder.clone(), path_value.clone())
        .id(path_id.clone())
        .on_input(Message::EditPath)
        .width(Length::Fill)
        .into()
})
.minimum_width(|_, _| 150.0)
.preferred_width(320.0);

let fields = form::fields(
    vec![
        form::Field::new(machine_field_label, machines),
        form::Field::new(path_field_label, path),
    ],
    112.0,
);
```

### Menus

A window has one open menu at a time, and its owner, the app's
`window::WindowUi<R>`, draws it. A menu is opened in one of two ways: a part of
the view declares it, or the app provides it (at the end of this section).

Most hang from the thing they act on, and are declared where that is drawn, as
a whole `menu::Menu<M>` in the view's own message type. On the parts of a view
there are two words:

- `.menu(m)` is the part's own menu. A right press on the part opens it at the
  pointer, and so does the press of a `MenuButton` in the part, under that
  button.
- `.opens(m)` is what the control in the part opens, and nothing else does: a
  Sort ▾ button's orders. A `Dropdown` has its list with it.

```rust
use household_widgets::view::{
    Dropdown, IntoPart, Kind, Label, Menu, MenuButton, MenuItem, Part, row,
};

#[derive(Clone)]
enum Message {
    Delete(u64),
    Size(u64, usize),
}

fn sheet<'a>(key: u64, title: &'a str) -> Part<'a, Message> {
    let menu = Menu::new().item(MenuItem::new("Delete", Message::Delete(key)));
    let size = Dropdown::new(["Small", "Large"], Some(0), move |at| Message::Size(key, at));
    row(
        Kind::ListRow,
        [
            Label::new(title).named("title"),
            size.named("size"),
            MenuButton::more(format!("More about {title}")).named("more"),
        ],
    )
    .named(format!("sheet-{key}"))
    .menu(menu)
}
```

A press asks for a menu, and the nearest thing round it that has one answers.
So the ⋮ says of no menu: it opens the row's. A right press on the dropdown
opens the row's too, since a dropdown answers its own press alone. The second
press on a control closes its menu.

Who has the keyboard's focus when a menu has closed goes by what closed it, and
is the same for every control that opens one. After a key (Escape, or Enter on a
row) it is the control. After anything else (a press on a row or outside, the
wheel, the application) it is what had the focus as the menu opened; a press on
a control drops the focus, so after a menu worked with the pointer alone it is
nothing. A menu that the pointer opened has no row for its target until an
arrow gives it one.

The menu is known by the part's name path, so name the part from the thing's
key. A menu that has nothing in it now is the empty menu, `Menu::new()`, and is
passed over; do not leave the word out, or what is inside the part loses its
state. `View::problems` reports a part with a menu and no name, and a control
that opens a menu where nothing has one. The documentation of `view` ("Menus")
has the rest.

In a view of native elements the same is said with functions:

```rust
use cosmic::{Element, iced::advanced::widget::Id, iced::widget::column};
use household_widgets::dropdown::Dropdown;
use household_widgets::menu::{Menu, MenuItem};
use household_widgets::window::{UiEvent, WindowUi, context_menu};

#[derive(Clone)]
enum Message {
    Delete(u64),
    Size(usize),
}

fn row(key: u64) -> Element<'static, Message> {
    let menu = Menu::new().item(MenuItem::new("Delete", Message::Delete(key)));
    context_menu(Id::new(format!("row-{key}")), menu, cosmic::widget::text("A row"))
}

/// A window of an app with no menu roots of its own (`()`)
fn window(owner: &WindowUi<()>) -> Element<'_, UiEvent<(), Message>> {
    let size = Dropdown::new(["Small", "Large"], Some(0), Message::Size);
    let view = column![row(7), row(8), size.element("text-size")];
    owner.mount(view, Vec::new(), |message| message).into()
}
```

`WindowUi::new(find_icon)` wants the function that finds one of the app's
bundled icons by its name (`menu::FindIcon`): the check, the two radio glyphs
and a branch's arrow, which every menu of the window is drawn with.

`menu_button(source, menu, button)` is the same for a button. The button
publishes `window::Toggle` where it would publish its press, and the window
opens or closes the menu for it. `menu_control(button)` is the button alone,
which opens the menu of the nearest source round it.

A button that opens a menu is drawn pressed while its menu is open, and says so
to assistive technology. The window tells it. An app says nowhere what is open:
it gives the menu's first card the opener's identity as its source.

While a menu is open the window reads it again at each view, so it shows and
does what its source declares now. An empty menu is no menu, and a press, a
right press or a control's, is then for the menu round it.

The first argument is the identity of the thing the menu acts on, and the open
menu stays with it: make it from the thing's key, never from its place. When a
row above leaves, a menu that is known by its place passes to the next row.
Identities are one namespace in the window, across rows, buttons and the names
of dropdowns: a row and the button in it that both have menus need two.
A pop-up over the view is in the same namespace: what is shown in both, with a
menu in each, needs an identity for each. A menu opened in the pop-up under an
identity that the view has too would hang from the view's, under the pop-up.

A menu whose target only the app can tell (a menu bar, a split button, the tab
under the pointer) opens a root `R` of the app's own, through `trigger`,
`context_root` or `MenuBar`. The app makes its cards with
`ChainRequest::menu_panels`, which are the same cards, and gives them to
`mount` as its second argument.

The last argument of `mount` says how a declared message becomes one of the
window's. The views of a window are in one message type, and a menu declared in
another, under an `Element::map`, cannot be opened.

`WindowUi::menu_mistakes` lists what is wrong in the menus of the present view:
one in a foreign message type, or two sources that declare a menu under one
identity. A source declares its menu when it is laid out, so a test of an app's
view builds the view once (`UserInterface::build`) and asks, while it keeps what
it built, that the list is empty. What a pop-up of the toolkit's shows (a
dialog) is laid out with the window's first event, so a view that has one is
given an event before the test asks.

A menu opens in the same way from a source in such a pop-up, and is above it.
Its card meets its source at its visible edge, with no gap and their starts or
their ends on one line; the shadow round the card must still fit in the window,
so a card whose source is within 8 px of the window's edge is moved inward.

### Compositional menus and hover cards

`menu_parts` and `popup` are an experimental alternative to the native menu
controller, with attached-surface placement inside `layout`. Terminal is trialling
them for its model selector and composer overflow; the legacy API remains.

`menu_parts::row_content` reserves the leading slots declared by `RowSlots`
even when an individual row has no mark or icon. Its remaining cell puts the
label on the left and optional trailing content on the right. There is no
separate shared shortcut column. `groups` and `expandable` accept arbitrary
elements, so a heading or text field is ordinary content. Expansion state and
the consequences of an action remain explicit application state.

`action_row` requires a `TooltipChoice`, including an explicit `NoTooltip`.
Passing no press message disables activation without removing the outer hover
target. `action_row_with` also configures the native button, for example its
native style. The convenience `action_row` still uses the legacy tooltip adapter.
`menu_surface` instead wraps resolved rows with `hover_card`, giving disabled
explanations the engine-owned placement described below.

`popup::host(base).chain(panels)` presents one application-owned menu chain
using an in-window Iced overlay. Each `Panel` takes an `Attachment` and staged
`Child` representations. `layout::choose_attached` measures against each
declared anchor offer and returns the complete `AttachedPlan`; committing uses
the engine's existing geometry and native verification. There is no later
move-back-inside-window operation. A non-fitting surface reports failure;
scrolling must be a declared representation.

Panel children get input before menu navigation. `FocusTarget` opts native
focusable IDs into navigation without examining child widget types. A target
that shows whenever it has the focus, as a text box does by its caret, says so
with `.shows_its_focus()`: a panel that begins at it gives it the focus also
where the pointer opened the panel, and a row gets it only from a key. The app
handles dismiss/close messages and supplies stable panel keys: retain a key
across resize, change it when replacing a panel with a different menu.

`list_navigation::Navigation<Id>` owns stable target identity and ordering,
with an explicit axis and clamp/wrap end policy. It keeps disabled entries
reachable while separating activation from navigation and application selection.
Menus layer branch entry/return on this model; `focus_regions::regions` uses it
for an editor and declared control groups. The native tree determines which
configured IDs exist in the accepted responsive layout. F6 switches regions,
Tab switches control groups, and each group's axis determines its arrow keys.
The editor retains its own Tab completion and selection. An open menu forwards
region/group navigation after restoring its trigger.

`menu_parts::row_style`, `row_target` and `inline_group` share the selected wash,
muted expansion frame and separate dark-grey keyboard target. The adjoining
bottom contour derives from the frame's actual inset. Style helpers do not
change font weight: a menu draws its chosen and open labels in the Interface
emphasised style itself. Inline branches expand only on explicit activation.

`popup::Anchors` records live sources during native overlay traversal. Wrap a
popup trigger with `anchors.trigger(id, content)` and attach its panel using
`Panel::source(id)`. Hidden sources fail placement, allowing the application to
close their sessions. Named sources are keyed by logical identity across rebuilds.
`popup::focus_target` exposes native focus operations for controls that do not
provide them themselves; do not duplicate its ID on the wrapped child.

`Alignment::StartBounded` declares a bounded cross-axis origin while preserving
the requested side. `hover_card::hover` takes the same registry and explicit
stages/candidates. The engine first offers clear regions beside finite popup
rectangles, then permits overlap if no declared useful representation fits.
Hover cards paint above menus and take no input. An open source suppresses its
own hover; unrelated sources remain eligible. One registry owns one active hover.
During incremental migration, `Host::open_sources` registers triggers whose
menus are still provided by another native controller. Their own information
uses the same suppression and timer-reset policy as shared menu sources.

Pointer movement and keyboard navigation share that information owner without
moving each other's native focus. Both start the same 500 ms delay; a stationary
pointer cannot reclaim ownership on redraw. Alt+H opens the current target's
information immediately, including disabled explanations. Escape first dismisses
information and suppresses reopening for the unchanged target, then closes a
menu branch on the next press. Window deactivation cancels the transient chain,
information and pending timers. Native input children receive editing keys first.

A window makes the cards of its menus from resolved menu metadata and these
components (`menu_surface`). `window::MenuPlace` says where the root card opens
and with that how wide it is: a right-click menu and a button's menu are as wide
as `Menu::width` says; a menu bar's is as wide as its rows need, or as the app
gives; and a dropdown's list is as wide as its trigger is drawn, or as its own
rows need, whichever is more, where the window has the room. Shadow space is
additional. A submenu's own card keeps the width of its family, and one shown
inside its parent has its parent's width minus the frame's insets.
A submenu opens to the right of its parent, or to the left where there is no
room, and a menu with no room for all its rows scrolls.

Structural panel/list policy is currently supplied through explicit candidate
families, rather than inferred from arbitrary widget ancestry. Full menu
accessibility and coordination with legacy popup producers remain migration work.
The native component fixture's optional `HOUSEHOLD_MENU_FIXTURE_OUT` output
contains raw RGBA frames with dimensions in the filename.

`text_menu(target, &words, find_icon)` wraps a native text input, editor or
selectable text. Supply localized `TextMenuWords` and a `menu::FindIcon` for the
native command rows; `.actions(menu)` adds resolved application actions, and
`.history(TextMenuHistory::of(&text_box, on_action))` a text box's Undo · Redo
after Select all, publishing the box's own messages. With text selected the
menu starts with Copy (rule 28). `resolved_menu` gives the rows for a context,
for an app's tests. The
widget snapshots those messages when opened, preserves native editing and
selection, and presents disabled explanations from native capabilities. Put
caret or tooltip wrappers outside the resulting element. Enable this crate's
`a11y` feature whenever the app enables libcosmic accessibility, so the
wrapped target contributes its accessibility nodes. The app's libcosmic
patch must also resolve `iced_accessibility` to the same fork revision.

The shared layout engine separates component forms from the parent's stage
order. `layout::Stage::new(level, content)` requests one exact level and one
arrangement; `layout::stages(vec![...])` tries the stages in the supplied order.
For example, a policy can try a preferred row, a mildly compact row, then a
mildly compact column. Another can try the column before compaction. There is
no individual descendant scheduler or enumeration of child combinations.
Levels are `Preferred`, `Mild`, `Strong` and `AllPermitted`; the last respects
component restrictions and does not grant permission to hide.

Build native leaves with `layout::child(view)`, and composites with
`row_child(children, spacing)`, `column_child(children, spacing)` or
`wrap_child(children, spacing)`. Wrapping keeps immediate children atomic.
Every composite forwards the candidate level unchanged. `Child::view(level)`
also renders at that exact level; only the responsible root chooses a stage.
A component family can hide its implementation behind this same contract.
`forms(vec![(Level::Preferred, expanded_child), (Level::Strong, menu_child)])`
selects the family's own structured form: Mild inherits the expanded form,
but its descendants still receive Mild. This preserves composite continuous
ranges without requiring the parent to enumerate descendant alternatives.

`Child::query(level, renderer)` returns intrinsic preferred/minimum summaries.
`query_at(level, renderer, available_size)` returns complete `GeometryPlan`
geometry or an allocation error. Native content is remeasured at its allocated
width with unbounded height, so wrapped text supplies its actual height and
cannot certify a fit by being vertically clipped. `.minimum_width(...)`
explicitly declares a useful width range; a floor above an intrinsic Fill
measurement raises preferred width too, rather than being silently lost.
For a native leaf that reports infinite intrinsic width, a finite useful floor
also supplies the initial probe width. This is a preferred offer, not a maximum:
allocated Fill content can still grow. NaN and other invalid measurements remain
errors. Allocated Fill content consumes its actual width, while intrinsic queries
remain compressed. The view must actually support its declared range. A column
measures children at their allocated widths before allocating vertical space;
wrapping includes all row heights and spacing. Both dimensions must fit.

`layout::choose_stage(&stages, &renderer, available_size)` returns a
`StagePlan` with stage index, level and recursive geometry, or `NoFit`.
Geometry includes immediate-child indices, positions and allocated boxes;
hidden children are omitted. Each stage starts from its own preferred sizes,
so width released by menu compaction can restore a sibling title. The chosen
plan is used to render, rather than recomputing row membership during commit.
Native leaf dimensions are checked again during commit. If live widget state
causes disagreement with the isolated query, the root drops that rejected
event/overlay/accessibility tree and tries the next declared stage. It reports
no fit only after exhausting the stages.

`ResponsiveLevels::selection()` exposes the last selection result. With no
fit, the default native content is empty; `.fallback(|| element)` provides an
explicit alternative while the result remains `Err`. This intentionally
replaces the old implicit last-level/clipped fallback. The standalone
`first_fitting(...)` query remains available. The compatibility conveniences
`responsive(max_level, view)`, `responsive_child(max_level, root)` and
`row(max_level, children, spacing)` all use the same staged engine with a
successive-level policy. `.width(...)` and `.height(...)` set the root's
allocation; defaults are fill width and shrink height.

`allocate_width(available, capacities)` shares a shortage at each child's
original `weight * (preferred - minimum)` rate, clamps at minima and
redistributes using remaining original rates. Higher weights shrink faster;
zero protects preferred size. It leaves surplus unallocated and returns an
explicit error when lower bounds do not fit. Rows and columns reuse that
allocator on their respective allocation axes. Internal child weights and the
outward composite weight remain separate. `.grow(...)` shares width surplus;
`.grow_height(...)` shares height surplus in a column. Growth is separate from
shrink. `spacer(minimum)` supplies an elastic horizontal gap, and optional
`.round_width_up()` rounds a child's width offers without changing native
measurement or the continuous allocator.

`Child::map_view(|element| ...)` adds geometry-preserving styling at a
component boundary, retaining structured queries and useful ranges.
Decorators must not add padding, change dimensions or overflow their box;
native commit checks the decorated component as well as its leaves. Queries
do not invoke decorators, and undecorated controls keep their original native
state shape. A decorator is given one widget, the component at its plan's
size, and does not re-place the parts of the component it decorates: it
cannot reach them. So `Level` is for a native row given to it directly, where
it finds the label and caption lines and forwards accessibility; given to
`map_view` it finds nothing to level and does nothing, without a fault. A
part of a layout is levelled by its plan.

`framed_child(content, padding, decorate)` adds explicit chrome instead. It
subtracts the declared insets before negotiating the immediate child, retains
its forms and useful minima, and verifies the native decoration at commit.
`popup_surface::reserve_shadow` uses this adapter for the common menu/hover
shadow; its transparent allowance participates in window containment.

`PresentationFamily` declares a default and supported `Presentation` pairs.
`Emphasis` (normal/emphasised) and `Detail` (concise/verbose) resolve independently:
an explicit instance request wins over immediate composition defaults, then
family defaults. `prepare(instance, defaults, build)` builds an ordinary `Child`
once, or returns `UnsupportedPresentation` without invoking the builder. Nothing
cascades implicitly to descendants. Unsupported presentation is distinct from
layout no-fit; existing menu adapters support only normal/concise.

Prepared children and their plans carry private snapshot identities. Rebuild a
child when data, presentation, font, theme or density dependencies change;
factories must capture immutable prepared data. A retained plan cannot certify
a rebuilt child just because its dimensions coincide. Rust cannot enforce
immutability of arbitrary factory captures, so this remains a caller obligation.

`Child::report_information(SourceId, revision, report)` declares family-local
`InformationId` losses (`Shortened` or `Omitted`) for each queried form.
`GeometryPlan::reports()` inspects trial facts without publishing them.
`SourceReports` collects facts only through the accepted, verified native tree;
collect afresh after layout and match the content revision. A missing report
does not mean all information is visible. `Anchors::reported_anchor` bridges
accepted source facts into the live popup registry, available through
`Anchors::information`. Hidden, mismatched or ambiguous sources publish no facts.
Status, independently useful previews and intentionally summarised information
are not automatically compaction losses.

Section navigation uses separate typed layout regions: `Region` declares a
stable identity, source revision, role and associations; `Child::report_region` or
`region_marker` attaches it to measured native content. `RegionReports` keeps
full window-space bounds after scrolling. Its `snapshot(revision)` validates
identities, ordering and associations, intersects declared viewport clips, and
combines explicitly marked headers and introductions. Different nested clip
chains currently return `UnsupportedClips`; missing introductions remain unknown.
They are never inferred from a widget's private child positions or text heights.

Wrap a complete reporting surface in `observe_regions` to receive changed
accepted geometry after initial layout, resizing, filtering and scrolling.
Repeated identical redraws emit nothing; invalidated layouts await a subsequent
redraw. Validate the source revision, then call `NavigationState::reconcile` once
on the complete snapshot before querying each column's current section. Requests
waiting to appear are distinct from destinations already visible; a destination
that leaves view cannot revive after later reflow. The consumer must explicitly
discard requests whose content was removed or became unreachable.

`scroll_intent::vertical` wraps a native scrollable to report deliberate vertical
wheel attempts, even at a boundary without offset movement, and native scrollbar
interaction. Events captured by nested children do not become page browsing.
It forwards accessibility and existing native scrolling behavior; touch,
keyboard browsing and general interaction ownership are not supplied by this
observer. Geometry reporting itself never implies user browsing.

`navigation_style::NavigationButton` is a button with the fixed-section
navigation presentation, which `navigation_style::paint` gives for a state. Consumers
supply semantic content and current state, choosing `Prominent` for orienting
panel navigation or `NonProminent` for Settings-style navigation. Text labels
use semibold; this component is distinct from content tabs and quick-access
toggles. Neutral hover replaces the neutral current wash. The target contour
resolves contrast against the displayed solid fill and its state overlay, and
uses adjacent white/dark strokes where required. Both strokes are drawn inside
the entry's own edge: a border is part of its box and takes no layout room, so
the entry is the same size focused or not and no footprint is reserved.
`.name(..)` names an entry to assistive technology, which an entry that is an
icon alone needs; without it the words in its content do.
This presentation adapter does not supply general interaction ancestry or the
complete keyboard navigation/window-return policy.

`hover_card::text_box` prepares wrapping text with normal/emphasised concise
presentations; `text_box_with` preserves application typography.
`normal_text_box_with` adapts an existing normal-only renderer explicitly.
`hover_box` frames any prepared box through the same layout and popup surface.
For contents conditional on source compaction, `hover_box_with_report` prepares
the box after source acceptance, passing an owned optional current report to
the composing factory. It reuses that prepared box across the hover's placement
queries. Missing facts remain explicit; source measurement never invokes the
hover factory. Prepared application data belongs in the factory's immutable
capture, rather than a query closure reading the live registry.
Richer contents use ordinary child compositions and family-owned renderers;
the host does not interpret their semantic roles or rearrange them.

`horizontal_scroll(content)` gives an unavoidably wide control an explicit
native horizontal viewport. Its embedded scrollbar has a separate shared lane,
reserved with or without overflow, so text and controls cannot be covered by
the bar. Tabs use the same scrollbar metrics.

`.hidden_when(|level| ...)` is explicit component permission for a hidden
form. It contributes no slot, spacing, event target, overlay or accessibility
nodes. A composite whose descendants are all explicitly hidden also leaves
no phantom outer gap. This is omission from the presentation, not a guarantee
of retained widget-local focus/history; keep canonical state outside the form.
`scroll_child(view, minimum_outer_size)` declares a native scrolling viewport.
Its view implements scrolling and includes its controls/scrollbar lane; its
minimum describes the whole useful viewport. The engine can allocate viewport
width/height without fitting the full content extent. If the native scrollable
reports an infinite intrinsic dimension, the declared minimum viewport supplies
that offer after a finite native probe verifies it. Scrolling is never an
invented global fallback or an excuse to clip a non-scrollable child.

Factories must have no application side effects: queries build disposable
native elements and state trees with the runtime's named states isolated.
Selected controls use ordinary tree reconciliation, retaining compatible focus
and open inline dropdowns on resize. Replacing a control type discards
incompatible native state; focus is not automatically transferred. External
surface popups require their owner's lifecycle handling. Native accessibility
capabilities are forwarded; enable this crate's `a11y` feature whenever the app
enables libcosmic accessibility.

Queries currently use exact native measurements, not persistent geometry
caches or estimates. General measurement caching and automatic window-minimum
updates remain separate work. The engine does not solve arbitrary
constraints or choose product policy: a declared stage deterministically
allocates its ranges, measures the result and checks it.

`tabs::Model::new(items, selected)` owns stable native tab entities and an ID.
Each `tabs::Tab` supplies its label and icon. Keep the model's selection derived
from the app's canonical section by calling `select(index)` whenever it changes.
`tabs::strip(&model, policy, on_select_index)` returns one queryable child; its
parent knows no tab labels or icons. The default height is 44; use
`.button_height(32)` for a native header slot. Every label is the
`InterfaceEmphasised` style and every icon letter-sized beside it; a caller gives
no size. Measurements, rendering, hover names and selection reveal use the
same native tab builder and actual renderer. They do not use the same shaped
labels: after a change of the interface size under tabs on screen the labels
drawn stay at the old size, and hover names and selection reveal are worked out
at the new one. Do not offer that change while tabs are shown (`tabs.rs`).

`tabs::Overflow::Dropdown` uses labels at levels 0/1, the active label and icons
at 2, and a named dropdown at 3. Inactive compact tabs keep native hover tooltips;
the shared presentation wrapper delegates tab events and keyboard operations.
`Overflow::Scroll { minimum_viewport }` keeps all labels and permits a scrolling
viewport from level 1. Its minimum viewport is distinct from its full content
width. An embedded scrollbar has its own 8px lane plus a 2px gap below the tabs.
The query therefore reports button height plus 10px, including when wide, so
scrolling does not change the row height. A 32px header cannot fit this form
without allocating more height or choosing a different overflow policy. Selection
changes and viewport resizing reveal the selected tab using measured native tab
bounds, while ordinary manual scrolling is retained. The native tab style is
the terminal's TabBar style with plain inactive title colours on hover and press.
Native segmented tabs currently expose no accessibility nodes or per-item name
API; that upstream limitation also applies through this component.
Native keyboard navigation remains delegated; revealing an offscreen focused
tab before activation needs a native focus-bounds hook that libcosmic does not
currently expose. Selecting it reveals it through the normal selection path.

The text box: "You were asked to implement a input text box. This obviously includes the usual functionality of such a box which includes ctrl + z" (Juliet, 6 Nov 2026). iced's `text_editor` with what it lacks: an undo history, Ctrl+Backspace and Ctrl+Delete, and Shift+click; iced already has the rest of the standard keys. Module `text_box`; its documentation has the steps Ctrl+Z goes back by.

| Call | Is |
| --- | --- |
| `TextBox::new()`, `TextBox::starting_with(text, caret)` | a box's text and caret with its undo history, nothing to undo yet; it derefs to iced's `Content`, so `text_editor(&text_box)`, `.text()`, `.selection()`. `caret` is a `text_box::Caret`: `Start`, `End`, or `At(cursor)` |
| `text_box.perform(action)` | does a `text_box::Action`: iced's own (`text_editor::Action` converts into it), `Undo`, `Redo`, `DeleteWordBefore`, `DeleteWordAfter`, `Extend` |
| `text_box.replace(text, caret)` | the app's change of the whole text: one step Ctrl+Z takes back; the same text again is no step |
| `text_box.amend(text, caret)` | the same change again, part of the last step (the saves of a text open in another editor) |
| `text_box.replace_with(text, caret, part)` | one step that is more than the text: `part`, the app's own side of it (a card stashed), comes back from `perform` as `Turn::Undone(part)` or `Turn::Redone(part)` for the app to undo or redo; `TextBox<P>` holds parts of type `P` |
| `text_box.undo_part()`, `text_box.redo_part()`, `text_box.forget_parts()` | before Undo or Redo, the part it would hand back; if the app can no longer undo or redo such parts, the history ends at the nearest of them, the typing between kept |
| `text_box.can_undo()`, `text_box.can_redo()` | for a menu's Undo and Redo |

`replace`, `replace_with`, the parts and `can_undo`/`can_redo` are the trait `household_widgets::Undoable`, written once for both boxes over one history (module `history`): import it to call them.
| `text_box::key_binding(press, on_action)` | the standard keys, for `.key_binding(..)`; an app with keys of its own handles them first and ends with this. Nothing while the box is unfocused, so the app keeps its own Ctrl+Z |
| `text_box::standard_keys()` | the keys a text box adds to iced's and what each does, the one list: the key binding goes by it, and an app shows it in its shortcuts and menus |
| `text_box::history_key(key, physical, modifiers)` | Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y alone, as an `Action`, for keys that reach a box other than as a focused widget |
| `text_box::editor(&text_box, look, on_action)` | libcosmic's `text_editor` over the box in the household look (`Look::prominent()` or `Look::normal()`, `.behind(window_behind)`): its actions, the standard keys, and the colours of a kept selection; set the rest (`.id`, `.placeholder`, `.padding`, an app's own `.key_binding`) on it, but no style |
| `text_box::styled(editor, look)` | an editor over text that is not a `TextBox`'s (a read-only source shown) in the same look |
| `look::State`, `Look::border(&theme, state)` | the border a kind draws in a state, for an app's tests to say what they expect |
| `text_box::wrap(editor, &text_box, on_action)` | round the editor, or the editor in its text menu, and nothing else (the type allows only those): Shift+click extends the selection, and the selection kept while the box is unfocused is drawn dimmed |
| `text_box::shift_click(editor, extend)` | Shift+click alone, for a box with an editor of its own |

A new draft is a new `TextBox` (the terminal's prompt, once sent). The history keeps 300 steps and at most 8 MB of text.

**A selection kept while unfocused is drawn dimmed**, as GTK draws a selection in a box that is not the focus: what the menu's Cut and Copy act on is always seen. Neither iced's editor nor libcosmic's input draws a selection without the focus, so `wrap` (and the short text box's widget) draws the box from a second widget tree, its state as when focused, while the box's colours give the kept look: the household's selection tint, the accent at 32 % over the box's background (rule 6, "What is highlighted, and how"), with the box's text colour moved only as far as the fill rule needs (`household_tones::on_tint`), in place of the solid accent of a box being typed into. `text_box::kept_selection_colours(theme, text, beneath)` gives the pair. Nothing of libcosmic changes.

### The look: two kinds of text box

Household rule 25a (Juliet, 8 Nov 2026, from the sheet in household-ui `sheets/text-box-look-sheet-*.png`: "the look should move into the shared widget but we have two cases a prominant text box (like the composer) which uses a thicker border width and the accent colour and normal text boxes which should be more subtle"). Module `look`, one place for both boxes; apps do not style text boxes.

| | at rest | hovered | focused | focused, window behind others |
|---|---|---|---|---|
| **Prominent** (a window's main input; the text box only) | 4 px rest colour | as at rest | 4 px accent | 4 px accent faded halfway |
| **Normal** (every other box and field) | 1 px rest colour | 1 px, the rest colour a 0.35 step towards the text | 2 px muted accent | 2 px rest colour |

Selected text on the solid accent is the text's own colour moved as far as reading needs, a grey going to the accent's on colour (rule 6, "What is drawn on a fill"). Both are rounded at libcosmic's `radius_s` and filled with the page's colour (rule 25d's light tone). A kept selection keeps the unfocused border. The rest colour is #5c5c5c on a dark theme and libcosmic's divider on a light one. The colour maths (`rest_border`, `hovered_border`, `faded_accent`, `muted_accent`) is household-tones'. An editable label (`short_text_box::editable`) keeps libcosmic's label look until it is edited.

Whether a window is behind others is the app's to say, per box, as it builds that window's view: `Look::behind(bool)` for an editor, `Field::behind(bool)` for a field. A theme-level value would not do: libcosmic draws every window with the theme of the window in front, which is also why an app whose windows have accents of their own (the terminal's tab colours) gives a prominent box its window's own with `Look::accent(colour)`.

### The short text box

"Yes we should have a "short text box" widget and much of the code can be shared between the text box and short text box but there are also obviously different" (Juliet, 8 Nov 2026). Module `short_text_box`: a one-line field over libcosmic's `text_input`, with the text box's history.

| Call | Is |
| --- | --- |
| `ShortTextBox::new()`, `ShortTextBox::starting_with(text)` | a field's value with its undo history, nothing to undo yet; it derefs to the `str`, and `.value()`. A value that is where the field starts (a page number shown as the pages move) is a new box |
| `ShortTextBox::sensitive()` | a box for values that are not secrets but must not linger (a card's name and expiry): Undo and Redo as ever, but the value it replaces, every step its history lets go of (past its bounds, Redo's when a new step is taken, parts forgotten) and all it holds when dropped are zeroized, and neither `Debug` nor its field's edits write its value out; `.is_sensitive()` |
| `PasswordBox::new()` | a password's value, with no history, as in GTK: `.perform(action)` (Undo and Redo do nothing), `.set(text, caret)`, `.take()` (the value handed over, the box empty again); it derefs to the `str` and writes nothing of it in `Debug`. Nothing of a password stays in memory it lets go of: each change zeroizes the value it replaces, in its own buffer, and dropping it zeroizes its value |
| `short.perform(action)` | does a `short_text_box::Action`: the field's `Edit`, `Undo`, `Redo`; a step with the app's part hands it back as `Turn` |
| `short.replace(text, caret)`, `short.replace_with(text, caret, part)` | the app's change of the value (clearing a search): one step Ctrl+Z takes back; the field puts its caret at `caret`, a `short_text_box::Caret` (`Start`, `End`, `At { anchor, caret }` in graphemes). The same value again by `replace` is nothing: no step, and the caret left where it is |
| `short.undo_part()`, `short.redo_part()`, `short.forget_parts()`, `short.can_undo()`, `short.can_redo()` | as the text box's (`Undoable`) |
| `short.perform_with(action, part)` | `perform`, a step the field's edit starts carrying the app's `part` (a search field's match, which its Undo brings back) |
| `short_text_box::text(&short, placeholder, on_action)` | the field, as libcosmic's `text_input` |
| `short_text_box::search(&short, placeholder, on_action)` | as `search_input`; `.on_clear(message)` shows its clear button, and the app clears the box with `replace` |
| `short_text_box::secure(&password, placeholder, on_action, hidden, on_toggle)` | as `secure_input`, over a `PasswordBox`, with its show-or-hide button when `on_toggle` is given; the other kinds take only a `ShortTextBox`, so a password cannot be shown plain nor a plain box keep a password's history |
| `short_text_box::shown(&password, placeholder, on_action)` | a `PasswordBox` shown as a plain one-line field, drawn as `text` draws one and the same size: a secret the person must see as it is typed (a password generated for them, a page's prompt answered), kept as a password is: no history, nothing of it written out, zeroized as it goes |
| `short_text_box::inline(..)`, `short_text_box::editable(.., editing, on_toggle_edit)` | as `inline_input` and `editable_input` |
| `.on_submit(m)`, `.on_clear(m)`, `.on_focus(m)`, `.on_unfocus(m)`, `.on_tab(m)`, `.on_paste(f)`, `.id`, `.width`, `.label`, `.helper_text`, `.error`, `.select_on_focus`, `.leading_icon`, `.trailing_icon` | on the field, passed on to libcosmic's input with the app's own messages; `.on_paste` is told after the box's own edit |
| `.behind(window_behind)` | the field's window is behind others: its focused border is the rest colour |
| `.invalid(at_fault)` | something is wrong with what it holds (a form's field at fault): libcosmic's single error border in every state, keeping the normal light fill (rule 25a and Juliet's 13 Nov correction); the app says what is wrong where it says it |
| `.accepts(fn(char) -> bool)` | only those characters are typed: a key or an input method's text with another is not given to the input (a host takes no space, a number no letter), whatever the keys' timing; what is pasted is the app's to filter |

The field is `text_menu(field, &words, find_icon).history(TextMenuHistory::of(&short, on_action))` for its menu with Undo · Redo, as a text box's editor is; a password's has no history to offer.

**Shared with the text box, one copy each:** the history and its bounds, the rules that make its steps (a run of typing ended by moving the caret, by a space after a word, by changing between typing and deleting; a paste, a cut, a word deleted and the app's change a step each; typing over a selection one step with the typing after it), the app's part of a step (rule 19b), everything `Undoable` offers, `standard_keys()` and its key matching, the text menu's Undo · Redo (`TextMenuHistory::of` takes either box), and the kept selection's look and drawing.

**Different, as one-line fields are:**

- The app keeps the value, as with `text_input`. The caret is the widget's, so each `Edit` the field reports says where the caret was and is, and the key that made it; an Undo puts back the caret and selection by asking the field, which does it when it is next built (the app returns no task).
- Enter submits; there are no new lines.
- Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y are taken only while the field is focused; otherwise the key goes on to the app (Marginalium's Ctrl+Z undoes its notes). A password field takes them and does nothing.
- Ctrl+Backspace and Ctrl+Delete are libcosmic's own, by words (to the start or end in a password), so they are not written again here; Shift+click, which `text_input` lacks, is added.
- libcosmic's input lets its selection go on Esc and Tab and keeps it when a press elsewhere takes the focus (a menu opened): that kept selection is the one drawn dimmed. It is drawn from the input's state as it was just before that press; if the value changes or a password is shown or hidden meanwhile, the kept selection is no longer drawn. An input in its error look keeps it, with the kept colours.

**The kinds** are libcosmic's own constructors, one function each, giving one widget, `Field`: the look of each stays libcosmic's, and everything else is the same code. What an input method commits is typing, part of the run going on.

### The busy mark and the frame policy

**`busy`**: libcosmic's indeterminate spinner and bar (its own look; this crate paints nothing) moving in steps of `busy::RATE` (10) a second instead of at the display's rate, and standing still while their window is behind others. Every busy mark steps on one grid, so several in a window share each frame.

| Call | Is |
| --- | --- |
| `busy::spinner(style)` | libcosmic's `indeterminate_circular`, letter-sized beside a text of `style` (16 px beside `Interface` at an interface size of 14, stroke 2.5); `.line_sized()` makes it the text's line (20 px, stroke 3); the stroke is an eighth of the size and a half; `.mark()` is that geometry, which `busy::raster::frames(mark, scale, ink)` (feature `spinner-gpu`) draws on a surface of its own, the same mark; `.track_color` is libcosmic's |
| `busy::bar(None)` | libcosmic's `indeterminate_linear`, stepped; `.width`, `.girth` are libcosmic's |
| `busy::bar(Some(fraction))` | libcosmic's `determinate_linear` as it is: its chase to a new value is a short run of frames that settles |

**`frames`**: which frames a window draws, applied by the window owner (`WindowUi::mount`, and the wrapper round its popups) to every update pass, so an app that mounts its windows through it has the policy with nothing else to wrap. Each window's two facts, in front (it or one of its own popups has the keyboard) and suspended, are kept once, in the owner's `Presence`, written only by the owner from the events iced hands the window itself, which are never dropped; the app reads them (`WindowUi::presence()`, thread-safe), hands the owner a reader for its platform's window-state event (`WindowUi::read_suspension`), and wraps each native popup's view in `frames::popup_of(parent_presence, view)`. Household widgets declare their frames, they do not demand them (Juliet, 29 Nov): every widget here asks only through `frames::request(shell, kind, at)` or `frames::redraw(shell, kind)`, and a clippy `disallowed-methods` rule (`clippy.toml`) fails the build on any other call of the shell's redraw methods outside `frames`. A busy mark's frames (`Kind::Motion`) keep their rate while the window is in front, and stand still behind others or hidden, woken when it is in front and shown again; what changes at a known moment (`Kind::Timer`: a running time, a tooltip's or submenu's opening delay) and what has just changed (`Kind::Change`) are drawn as asked. Anything unclaimed, a text field's caret blinking among it, is drawn as asked (Juliet, 29 Nov: "Let cursors blink"); nothing draws while the window is hidden. `WindowUi::set_focused_for_tests` and `set_suspended_for_tests` exist only with the `test-support` feature, for an app's tests. The module's comment has the whole table and a worked example.

## Depending on it

```toml
household-widgets = { git = "https://github.com/ThomasAndJuliet/household-kit.git" }
```

The crate depends on libcosmic as an app does, by upstream's URL with no rev:

```toml
libcosmic = { git = "https://github.com/pop-os/libcosmic.git", default-features = false }
```

Every household app has `[patch."https://github.com/pop-os/libcosmic.git"]` pointing at the household fork at the revision it pins. A patch replaces every dependency on that URL, so this crate is built with the app's own libcosmic: there is one libcosmic in the app's lock, selected by the app at a compatible fork revision. Naming the fork's URL here would give an app two libcosmics, and its `Element` would not be this crate's `Element`. `household-tones` is in the same repository and is used by path here, so an app that depends on both through household-kit's URL has one revision of each in its lock.

The workspace's root `Cargo.toml` has a `[patch]` for its tests, Clippy and CI. Apps using `TextMenu` must pin a compatible household libcosmic revision providing the native text target and session interfaces. This crate is tested against `cb889ef4bbfccd45739d5fa6f9140fd0e53df9fa`, which includes the native editing, popup and named-selection fixes; older fork revisions lack these interfaces or fixes. Cargo reads `[patch]` only from the workspace being built, so each app chooses its own compatible fork revision.

A Flatpak app needs the crate in its `cargo-sources.json`.

The content boxes (`content`: inline text and formulas, from household-kit's
`household-content`) are behind the `content` feature, so an app that uses
these widgets only for controls builds no Markdown parser, RaTeX or syntect:

```toml
household-widgets = { git = "https://github.com/ThomasAndJuliet/household-widgets.git", features = ["content"] }
```

Its kit crates (`household-content`, `household-type`) are named by the same
URL as `household-tones`, for the same reason.

## Panel interface foundations

`panel_layout` composes ordinary `layout::Child` boxes: `panel` stacks arbitrary
header and body children, `panel_forms` declares an expanded form and collapsed
strip, and `split` arranges panes and divider children on either axis. The normal
root `Stage` policy selects compaction; these helpers do not run another solver.
Fixed-section navigation remains a child and retains its own wrapping policy.

`sized_panel` accepts `panel_resize::Dimension` requests for width and height.
The underlying `Child::fixed_dimensions` keeps nested geometry and accepted
reports, reserves requested dimensions subject to useful minima, and rejects an
expanded form that cannot fit. Apply it to the expanded form before wrapping that
form in `layout::forms`; a collapsed strip must not inherit the expanded size.

`panel_resize::Drag` is an axis-independent interaction reducer supplied with
accepted adjacent sizes and measured minima. Automatic sizing resists the initial
tug using Cerea's barrier formula; manual movement is clamped to a valid interval.
Finish commits the affected requests; cancel retains the originals. `ordinary`
reports discrete collapse when a manual request cannot fit; `reopen` calculates
the agreed temporary fit for explicit reopening without overwriting the saved
request. Feed those results to existing box composition, not a separate allocator.

`panel_state` distinguishes persistent panel roles, content identity, logical
ownership, presentation host, user intent and accepted pane forms. A hidden
detached child remembers its host. Prepared reveal uses the existing navigation
token and returns a cancellable effect; recheck it immediately before queued
selection/scroll/native activation. Prepared promotion transfers existing content
to an independent owner and installs fresh replacement content in the original
role. Stale or invalid commits return prepared resources to their caller.

`panel_header::header` composes arbitrary leading content with a trailing menu
and toggle, on the shared square grey surface. `row_child_top` and
`Child::fill_width` keep these controls at the top right when navigation wraps.
`panel_divider::PanelDivider` draws the double-line grab area, captures pointer
dragging through native rebuilds, and cancels on Escape, focus loss or meaningful
external geometry changes. Feed it accepted adjacent bounds and measured minima;
`GeometryPlan::minimum_height()` exposes the width-dependent vertical minimum.

`panel_fixture_tests` builds and renders a native two-pane example using these
components. It tests pointer dragging across rebuilds, saved sizes through
collapse/expand, panel hide/reopen and popup menu activation. Set
`HOUSEHOLD_PANEL_FIXTURE_OUT` when running the fixture to write raw RGBA frames
whose filenames specify their pixel dimensions. This is a headless native fixture,
not a standalone desktop application or proof of cross-window resource transfer.
The [native example captures](docs/evidence/panels/README.md) include the tested
expanded, collapsed and narrow-menu states with validation provenance.

These APIs are interface foundations, not a complete workspace manager.
Consumers still need tab movement, related-content highlighting integration,
keyboard/accessibility support for divider resizing, and retained-state rehosting. Content
services supply real destination/replacement resources and apply successful
promotion transfers atomically; the generic library does not create browser or
terminal sessions. Layout queries never run those effects. Terminal has not been
migrated to these APIs. See household-ui's `PANELS.md` for the agreed contract and
its stress cases; tests here cover geometry, reducer and native event boundaries.

## Adding a widget

1. Move the best of the apps' copies here, one module per widget, and keep its behaviour unless a rule says otherwise. Work out what every app's call sites use first, so that each changes by a line.
2. Take colours from `household-tones`. If the maths is missing, add it there.
3. Add tests that draw the real widget with iced's headless tiny-skia renderer and read the pixels, as `src/switch_tests.rs` does: the expected look comes from the rule's own values, or from libcosmic's widget drawn beside it.
4. Name the rule and Juliet's words in the module's documentation.
5. Build against the supported libcosmic revisions. `TextMenu` requires the native text target and session interfaces; older revisions cannot build it. `Widget` and the theme can change between revisions.

## Checks and CI

Run the [workspace preflight](../../README.md#checks) before pushing. To
repeat just the `widgets` job from the workspace root, run

```sh
scripts/preflight widgets
cargo test -p household-widgets --locked
cargo test -p household-widgets --all-features --locked
```

The `check` job checks formatting across the workspace. The `widgets` job
installs libcosmic's system libraries and the COSMIC icon theme first. Pushes,
same-repository pull requests and manual runs use the household's self-hosted
runner unless `CI_RUNNER` is `hosted`. Pull requests from forks always use a
GitHub-hosted runner with a read-only token.

## Licence

GPL-3.0-only, because the code comes from Cerea, which is under that licence.

`layout::spacer(minimum)` reports a fixed minimum gap during queries and grows
into remaining row space. `Child::grow(weight)` shares surplus after preferred
widths fit; it is independent of the shrink weight. Nested components remain
explicit: give a composite a grow weight when its parent should offer it extra
space. An expanding gap therefore needs no application-specific width estimate.

`Child::round_width_up()` rounds only that component's measured width offers
up to whole logical pixels, for aligned control origins. It leaves the native
measurement function and the continuous allocation algorithm unchanged.
