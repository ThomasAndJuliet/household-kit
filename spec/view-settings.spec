# page	View: Settings
# source	8cae14ede4d03df679b00697b88d6a6245b2f355a5d6ddf72a80138b79fc3ad3
# tool	figcraft-cli 0.21.0
frame	setting-row	1	Preferred	520x76	Stage=1;Place=Card	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	189	60	-	floor=label;grows=true;share=shrinks	Density ¶ How much room the interface leaves round things.
part	setting-row/control	221	25	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Density ¶ How much room the interface leaves round things.
part	setting-row/control	24	58	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
frame	setting-row	3	Preferred	240x110	Stage=3;Place=Card	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	192	60	-	floor=label;grows=true;share=shrinks	Density ¶ How much room the interface leaves round things.
part	setting-row/control	24	76	192	26	-	overflow=scrolls sideways;share=grows	Compact ¶ Standard ¶ Spacious
frame	setting-row	1	Preferred	520x76	Stage=1;Place=Panel	-	PanelSettingRow	ownRoot=true	-
part	setting-row/label	8	8	221	60	-	floor=label;grows=true;share=shrinks	Density ¶ How much room the interface leaves round things.
part	setting-row/control	237	25	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Panel	-	PanelSettingRow	ownRoot=true	-
part	setting-row/label	8	8	324	42	-	floor=label;grows=true;share=shrinks	Density ¶ How much room the interface leaves round things.
part	setting-row/control	8	58	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
frame	setting-row	3	Preferred	240x110	Stage=3;Place=Panel	-	PanelSettingRow	ownRoot=true	-
part	setting-row/label	8	8	224	60	-	floor=label;grows=true;share=shrinks	Density ¶ How much room the interface leaves round things.
part	setting-row/control	8	76	224	26	-	overflow=scrolls sideways;share=grows	Compact ¶ Standard ¶ Spacious
frame	settings-view	1	Preferred	1600x900	Stage=1	-	Page	-	-
part	settings-view/title	24	0	1552	56	Header	share=grows	Settings
part	settings-view/search	24	80	1552	32	GroupRelated	-	-
part	settings-view/search/box	24	80	1349	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	1385	83	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	136	1552	764	GroupSeparate	-	-
part	settings-view/settings/sections	24	136	220	764	RowList	share=fixed	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	268	136	1308	764	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	268	136	1308	1113	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	268	136	642	1113	GroupSeparate	cap=card;floor=card column;grows=true;share=shrinks	-
part	settings-view/settings/cards/columns/column-1/appearance	268	136	642	273	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	268	166	642	243	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	268	166	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	292	174	515	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	815	182	71	26	-	share=fixed	Light
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	268	225	642	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	292	233	534	60	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	834	250	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	268	302	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	292	310	534	42	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	834	318	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4	268	361	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/label	292	375	311	20	-	floor=label;grows=true;share=shrinks	Density
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/control	611	372	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
part	settings-view/settings/cards/columns/column-1/font	268	433	642	186	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	268	463	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	268	463	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	292	477	477	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	777	474	109	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	268	512	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	292	520	448	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	748	528	138	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	268	571	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	292	585	386	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	686	579	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	268	643	642	186	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	268	673	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	268	673	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	292	681	502	42	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	802	689	84	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	268	732	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	292	746	386	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	686	740	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	268	781	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	292	795	534	20	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	834	792	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	268	853	642	186	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	268	883	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	268	883	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	292	891	534	42	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	834	899	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	268	942	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	292	956	418	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	718	953	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	268	991	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	292	1005	534	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	834	1002	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	268	1063	642	186	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	268	1093	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	268	1093	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	292	1107	377	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	677	1104	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	268	1142	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	292	1150	386	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	686	1155	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	268	1201	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	292	1215	534	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	834	1212	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2	934	136	642	887	GroupSeparate	cap=card;floor=card column;grows=true;share=shrinks	-
part	settings-view/settings/cards/columns/column-2/machines	934	136	642	186	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-2/machines/card	934	166	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-1	934	166	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-1/label	958	174	519	42	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-2/machines/card/row-1/control	1485	182	67	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-2/machines/card/row-2	934	225	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-2/label	958	239	386	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-2/machines/card/row-2/control	1352	233	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-2/machines/card/row-3	934	274	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-3/label	958	288	534	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-2/machines/card/row-3/control	1500	285	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2/passwords	934	346	642	137	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-2/passwords/card	934	376	642	107	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/passwords/card/row-1	934	376	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/passwords/card/row-1/label	958	384	475	42	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-2/passwords/card/row-1/control	1441	392	111	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-2/passwords/card/row-2	934	435	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/passwords/card/row-2/label	958	449	534	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-2/passwords/card/row-2/control	1500	446	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2/projects	934	507	642	176	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-2/projects/card	934	537	642	146	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/projects/card/row-1	934	537	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/projects/card/row-1/label	958	551	386	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-2/projects/card/row-1/control	1352	545	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-2/projects/card/row-2	934	586	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/projects/card/row-2/label	958	600	534	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-2/projects/card/row-2/control	1500	597	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2/projects/card/row-3	934	635	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/projects/card/row-3/label	958	649	417	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-2/projects/card/row-3/control	1383	646	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-2/terminal-pane	934	707	642	165	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-2/terminal-pane/card	934	737	642	135	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/terminal-pane/card/row-1	934	737	642	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/terminal-pane/card/row-1/label	958	745	345	60	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-2/terminal-pane/card/row-1/control	1311	762	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-2/terminal-pane/card/row-2	934	814	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/terminal-pane/card/row-2/label	958	822	534	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-2/terminal-pane/card/row-2/control	1500	830	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2/about	934	896	642	127	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-2/about/card	934	926	642	97	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/about/card/row-1	934	926	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/about/card/row-1/label	958	940	534	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-2/about/card/row-1/control	1500	937	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2/about/card/row-2	934	975	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/about/card/row-2/label	958	989	433	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-2/about/card/row-2/control	1399	986	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	2	Preferred	1100x860	Stage=2	-	Page	-	-
part	settings-view/title	24	0	1052	56	Header	share=grows	Settings
part	settings-view/search	24	80	1052	32	GroupRelated	-	-
part	settings-view/search/box	24	80	849	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	885	83	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	136	1052	724	GroupSeparate	-	-
part	settings-view/settings/sections	24	136	220	724	RowList	share=fixed	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	268	136	808	724	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	268	136	808	2024	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	312	136	720	2024	GroupSeparate	cap=card;floor=card beside;grows=true;share=shrinks	-
part	settings-view/settings/cards/columns/column-1/appearance	312	136	720	273	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	312	166	720	243	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	312	166	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	336	174	593	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	937	182	71	26	-	share=fixed	Light
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	312	225	720	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	336	233	612	60	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	956	250	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	312	302	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	336	310	612	42	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	956	318	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4	312	361	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/label	336	375	389	20	-	floor=label;grows=true;share=shrinks	Density
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/control	733	372	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
part	settings-view/settings/cards/columns/column-1/font	312	433	720	186	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	312	463	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	312	463	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	336	477	555	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	899	474	109	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	312	512	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	336	520	526	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	870	528	138	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	312	571	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	336	585	464	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	808	579	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	312	643	720	186	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	312	673	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	312	673	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	336	681	580	42	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	924	689	84	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	312	732	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	336	746	464	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	808	740	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	312	781	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	336	795	612	20	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	956	792	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	312	853	720	186	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	312	883	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	312	883	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	336	891	612	42	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	956	899	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	312	942	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	336	956	496	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	840	953	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	312	991	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	336	1005	612	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	956	1002	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	312	1063	720	186	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	312	1093	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	312	1093	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	336	1107	455	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	799	1104	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	312	1142	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	336	1150	464	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	808	1155	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	312	1201	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	336	1215	612	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	956	1212	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	312	1273	720	186	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	312	1303	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	312	1303	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	336	1311	597	42	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	941	1319	67	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	312	1362	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	336	1376	464	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	808	1370	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	312	1411	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	336	1425	612	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	956	1422	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	312	1483	720	137	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	312	1513	720	107	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	312	1513	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	336	1521	553	42	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	897	1529	111	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	312	1572	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	336	1586	612	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	956	1583	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	312	1644	720	176	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	312	1674	720	146	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	312	1674	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	336	1688	464	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	808	1682	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	312	1723	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	336	1737	612	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	956	1734	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	312	1772	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	336	1786	495	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	839	1783	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	312	1844	720	165	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	312	1874	720	135	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	312	1874	720	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	336	1882	423	60	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	767	1899	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	312	1951	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	336	1959	612	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	956	1967	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	312	2033	720	127	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	312	2063	720	97	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	312	2063	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	336	2077	612	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	956	2074	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	312	2112	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	336	2126	511	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	855	2123	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	3	Preferred	700x800	Stage=3	-	Page	-	-
part	settings-view/title	24	0	652	56	Header	share=grows	Settings
part	settings-view/search	24	80	652	32	GroupRelated	-	-
part	settings-view/search/box	24	80	449	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	485	83	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	136	652	664	GroupSeparate	-	-
part	settings-view/settings/sections	24	136	652	56	RowList	share=grows	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	24	216	652	584	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	24	216	652	2024	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	24	216	652	2024	GroupSeparate	cap=card;share=grows	-
part	settings-view/settings/cards/columns/column-1/appearance	24	216	652	273	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	24	246	652	243	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	24	246	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	48	254	525	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	581	262	71	26	-	share=fixed	Light
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	24	305	652	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	48	313	544	60	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	600	330	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	24	382	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	48	390	544	42	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	600	398	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4	24	441	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/label	48	455	321	20	-	floor=label;grows=true;share=shrinks	Density
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/control	377	452	275	26	-	share=fixed	Compact ¶ Standard ¶ Spacious
part	settings-view/settings/cards/columns/column-1/font	24	513	652	186	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	24	543	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	24	543	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	48	557	487	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	543	554	109	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	24	592	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	48	600	458	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	514	608	138	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	24	651	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	48	665	396	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	452	659	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	24	723	652	186	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	24	753	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	24	753	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	48	761	512	42	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	568	769	84	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	24	812	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	48	826	396	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	452	820	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	24	861	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	48	875	544	20	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	600	872	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	24	933	652	186	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	24	963	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	24	963	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	48	971	544	42	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	600	979	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	24	1022	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	48	1036	428	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	484	1033	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	24	1071	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	48	1085	544	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	600	1082	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	24	1143	652	186	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	24	1173	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	24	1173	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	48	1187	387	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	443	1184	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	24	1222	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	48	1230	396	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	452	1235	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	24	1281	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	48	1295	544	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	600	1292	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	24	1353	652	186	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	24	1383	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	24	1383	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	48	1391	529	42	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	585	1399	67	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	24	1442	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	48	1456	396	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	452	1450	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	24	1491	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	48	1505	544	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	600	1502	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	24	1563	652	137	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	24	1593	652	107	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	24	1593	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	48	1601	485	42	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	541	1609	111	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	24	1652	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	48	1666	544	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	600	1663	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	24	1724	652	176	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	24	1754	652	146	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	24	1754	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	48	1768	396	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	452	1762	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	24	1803	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	48	1817	544	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	600	1814	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	24	1852	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	48	1866	427	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	483	1863	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	24	1924	652	165	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	24	1954	652	135	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	24	1954	652	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	48	1962	355	60	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	411	1979	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	24	2031	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	48	2039	544	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	600	2047	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	24	2113	652	127	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	24	2143	652	97	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	24	2143	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	48	2157	544	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	600	2154	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	24	2192	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	48	2206	443	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	499	2203	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	4	Preferred	360x312	Stage=4	-	Page	-	-
part	settings-view/title	24	0	312	56	Header	share=grows	Settings
part	settings-view/search	24	80	312	70	GroupRelated	-	-
part	settings-view/search/box	24	80	312	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	24	124	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	174	312	138	GroupSeparate	-	-
part	settings-view/settings/sections	24	174	312	26	RowList	overflow=scrolls sideways;share=grows	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	24	224	312	88	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	24	224	312	2526	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	24	224	312	2526	GroupSeparate	cap=card;share=grows	-
part	settings-view/settings/cards/columns/column-1/appearance	24	224	312	367	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	24	254	312	337	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	24	254	312	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	48	262	185	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	241	270	71	26	-	share=fixed	Light
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	24	313	312	112	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	48	321	204	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	260	356	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	24	426	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	48	434	204	78	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	260	460	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4	24	521	312	70	SettingRow	ownRoot=true;stage=3	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/label	48	529	264	20	-	floor=label;grows=true;share=shrinks	Density
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/control	48	557	264	26	-	overflow=scrolls sideways;share=grows	Compact ¶ Standard ¶ Spacious
part	settings-view/settings/cards/columns/column-1/font	24	615	312	248	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	24	645	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	24	645	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	48	659	147	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	203	656	109	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	24	694	312	92	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	48	702	264	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	48	752	138	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	24	787	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	48	795	264	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	48	823	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	24	887	312	230	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	24	917	312	200	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	24	917	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	48	925	172	78	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	228	951	84	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	24	1012	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	48	1026	56	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	112	1020	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	24	1061	312	56	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	48	1069	204	40	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	260	1076	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	24	1141	312	204	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	24	1171	312	174	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	24	1171	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	48	1179	204	60	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	260	1196	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	24	1248	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	48	1262	88	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	144	1259	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	24	1297	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	48	1311	204	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	260	1308	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	24	1369	312	248	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	24	1399	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	24	1399	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	48	1407	264	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	48	1435	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	24	1470	312	98	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	48	1478	264	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	48	1528	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	24	1569	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	48	1583	204	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	260	1580	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	24	1641	312	232	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	24	1671	312	202	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	24	1671	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	48	1679	189	60	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	245	1696	67	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	24	1748	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	48	1756	264	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	48	1784	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	24	1825	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	48	1839	204	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	260	1836	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	24	1897	312	189	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	24	1927	312	159	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	24	1927	312	110	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	48	1935	264	60	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	48	2003	111	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	24	2038	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	48	2052	204	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	260	2049	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	24	2110	312	226	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	24	2140	312	196	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	24	2140	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	48	2148	264	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	48	2176	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	24	2217	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	48	2231	204	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	260	2228	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	24	2266	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	48	2274	264	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	48	2302	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	24	2360	312	217	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	24	2390	312	187	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	24	2390	312	128	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	48	2398	264	78	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	48	2484	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	24	2519	312	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	48	2527	204	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	260	2535	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	24	2601	312	149	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	24	2631	312	119	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	24	2631	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	48	2645	204	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	260	2642	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	24	2680	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	48	2688	264	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	48	2716	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	5	Preferred	360x180	Stage=5	-	Page	height=ranges;overflow=scrolls	-
part	settings-view/title	24	0	312	56	Header	share=grows	Settings
part	settings-view/search	24	80	312	70	GroupRelated	-	-
part	settings-view/search/box	24	80	312	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	24	124	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	174	312	2666	GroupSeparate	-	-
part	settings-view/settings/sections	24	174	312	116	RowList	share=grows	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	24	314	312	2526	GroupSeparate	share=grows	-
part	settings-view/settings/cards/columns	24	314	312	2526	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	24	314	312	2526	GroupSeparate	cap=card;share=grows	-
part	settings-view/settings/cards/columns/column-1/appearance	24	314	312	367	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	24	344	312	337	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	24	344	312	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	48	352	185	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	241	360	71	26	-	share=fixed	Light
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	24	403	312	112	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	48	411	204	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	260	446	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	24	516	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	48	524	204	78	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	260	550	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4	24	611	312	70	SettingRow	ownRoot=true;stage=3	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/label	48	619	264	20	-	floor=label;grows=true;share=shrinks	Density
part	settings-view/settings/cards/columns/column-1/appearance/card/row-4/control	48	647	264	26	-	overflow=scrolls sideways;share=grows	Compact ¶ Standard ¶ Spacious
part	settings-view/settings/cards/columns/column-1/font	24	705	312	248	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	24	735	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	24	735	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	48	749	147	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	203	746	109	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	24	784	312	92	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	48	792	264	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	48	842	138	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	24	877	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	48	885	264	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	48	913	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	24	977	312	230	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	24	1007	312	200	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	24	1007	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	48	1015	172	78	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	228	1041	84	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	24	1102	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	48	1116	56	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	112	1110	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	24	1151	312	56	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	48	1159	204	40	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	260	1166	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	24	1231	312	204	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	24	1261	312	174	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	24	1261	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	48	1269	204	60	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	260	1286	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	24	1338	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	48	1352	88	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	144	1349	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	24	1387	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	48	1401	204	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	260	1398	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	24	1459	312	248	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	24	1489	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	24	1489	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	48	1497	264	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	48	1525	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	24	1560	312	98	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	48	1568	264	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	48	1618	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	24	1659	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	48	1673	204	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	260	1670	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	24	1731	312	232	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	24	1761	312	202	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	24	1761	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	48	1769	189	60	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	245	1786	67	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	24	1838	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	48	1846	264	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	48	1874	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	24	1915	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	48	1929	204	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	260	1926	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	24	1987	312	189	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	24	2017	312	159	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	24	2017	312	110	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	48	2025	264	60	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	48	2093	111	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	24	2128	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	48	2142	204	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	260	2139	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	24	2200	312	226	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	24	2230	312	196	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	24	2230	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	48	2238	264	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	48	2266	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	24	2307	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	48	2321	204	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	260	2318	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	24	2356	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	48	2364	264	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	48	2392	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	24	2450	312	217	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	24	2480	312	187	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	24	2480	312	128	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	48	2488	264	78	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	48	2574	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	24	2609	312	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	48	2617	204	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	260	2625	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	24	2691	312	149	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	24	2721	312	119	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	24	2721	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	48	2735	204	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	260	2732	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	24	2770	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	48	2778	264	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	48	2806	153	26	-	share=fixed	Stable ¶ Nightly
frame	setting-row	1	Preferred	520x76	Stage=1;Place=Card;State=Changed	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	221	60	-	floor=label;grows=true;share=shrinks	Paper font ¶ The typeface conversations are set in on paper.
part	setting-row/label/changed	101	15	6	6	-	share=fixed	-
part	setting-row/control	253	25	243	26	-	share=fixed	New Computer Modern (LaTeX)
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card;State=Changed	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Paper font ¶ The typeface conversations are set in on paper.
part	setting-row/label/changed	101	15	6	6	-	share=fixed	-
part	setting-row/control	24	58	243	26	-	share=fixed	New Computer Modern (LaTeX)
frame	setting-row	1	Preferred	520x76	Stage=1;Place=Card;State=Unlinked	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	208	60	-	floor=label;grows=true;share=shrinks	Paper text size ¶ The size of a conversation's text on paper.
part	setting-row/use-shared	240	22	108	32	-	share=fixed	Use shared
part	setting-row/control	372	25	74	26	-	share=fixed	20 px
part	setting-row/chain	470	25	26	26	-	share=fixed	-
frame	setting-row	2	Preferred	340x98	Stage=2;Place=Card;State=Unlinked	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Paper text size ¶ The size of a conversation's text on paper.
part	setting-row/use-shared	24	58	108	32	-	share=fixed	Use shared
part	setting-row/control	156	61	74	26	-	share=fixed	20 px
part	setting-row/chain	254	61	26	26	-	share=fixed	-
frame	setting-row	3	Preferred	240x116	Stage=3;Place=Card;State=Unlinked	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	192	60	-	floor=label;grows=true;share=shrinks	Paper text size ¶ The size of a conversation's text on paper.
part	setting-row/strip	24	76	192	32	-	overflow=scrolls sideways;share=grows	-
part	setting-row/strip/use-shared	24	76	108	32	-	share=fixed	Use shared
part	setting-row/strip/control	156	79	74	26	-	share=fixed	20 px
part	setting-row/strip/chain	254	79	26	26	-	share=fixed	-
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Card;State=Highlighted	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	329	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	361	16	135	26	-	share=fixed	Match desktop
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card;State=Highlighted	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	24	58	135	26	-	share=fixed	Match desktop
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Card;State=Searched	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	329	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	361	16	135	26	-	share=fixed	Match desktop
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card;State=Searched	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	24	58	135	26	-	share=fixed	Match desktop
frame	setting-row	1	Preferred	520x122	Stage=1;Place=Card;State=Preview	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	13	224	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold
part	setting-row/preview	256	8	180	106	-	share=fixed	A line of a conversation, and bold
part	setting-row/control	444	48	52	26	-	share=fixed	-
frame	setting-row	2	Preferred	340x226	Stage=2;Place=Card;State=Preview	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	232	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold
part	setting-row/control	264	43	52	26	-	share=fixed	-
part	setting-row/preview	24	112	180	106	-	share=fixed	A line of a conversation, and bold
frame	setting-row	3	Preferred	240x260	Stage=3;Place=Card;State=Preview	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	192	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold
part	setting-row/control	24	112	52	26	-	share=fixed	-
part	setting-row/preview	24	146	180	106	-	share=fixed	A line of a conversation, and bold
frame	setting-row	4	Preferred	216x278	Stage=4;Place=Card;State=Preview	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	168	114	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold
part	setting-row/control	24	130	168	26	-	overflow=scrolls sideways;share=grows	-
part	setting-row/preview	24	164	168	106	-	overflow=scrolls sideways;share=grows	A line of a conversation, and bold
