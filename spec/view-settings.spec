# page	View: Settings
# source	44b43316fc445759ef9be425615fb18cc87f8c231d24e073620e2c33edecad09
# tool	figcraft-cli 0.21.0
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Card	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	202	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	234	16	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	24	58	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	3	Preferred	240x92	Stage=3;Place=Card	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	192	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	24	58	192	26	-	overflow=scrolls sideways;share=grows	Light ¶ Dark ¶ Match desktop
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Panel	-	PanelSettingRow	ownRoot=true	-
part	setting-row/label	8	8	234	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	250	16	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Panel	-	PanelSettingRow	ownRoot=true	-
part	setting-row/label	8	8	324	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	8	58	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	3	Preferred	240x92	Stage=3;Place=Panel	-	PanelSettingRow	ownRoot=true	-
part	setting-row/label	8	8	224	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	8	58	224	26	-	overflow=scrolls sideways;share=grows	Light ¶ Dark ¶ Match desktop
frame	settings-view	1	Preferred	1600x900	Stage=1	-	Page	-	-
part	settings-view/title	24	0	1552	56	Header	share=grows	Settings
part	settings-view/search	24	80	1552	32	GroupRelated	-	-
part	settings-view/search/box	24	80	1349	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	1385	83	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	136	1552	764	GroupSeparate	-	-
part	settings-view/settings/sections	24	136	220	764	RowList	share=fixed	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	268	136	1308	764	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	268	136	1308	1064	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	268	136	642	1064	GroupSeparate	cap=card;floor=card column;grows=true;share=shrinks	-
part	settings-view/settings/cards/columns/column-1/appearance	268	136	642	224	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	268	166	642	194	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	268	166	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	292	174	327	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	627	182	259	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	268	225	642	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	292	233	534	60	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	834	250	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	268	302	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	292	310	534	42	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	834	318	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/font	268	384	642	186	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	268	414	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	268	414	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	292	428	491	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	783	425	107	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	268	463	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	292	471	462	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	754	479	136	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	268	522	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	292	536	386	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	686	530	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	268	594	642	186	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	268	624	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	268	624	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	292	632	516	42	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	808	640	82	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	268	683	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	292	697	386	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	686	691	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	268	732	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	292	746	534	20	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	834	743	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	268	804	642	186	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	268	834	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	268	834	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	292	842	534	42	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	834	850	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	268	893	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	292	907	418	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	718	904	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	268	942	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	292	956	534	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	834	953	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	268	1014	642	186	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	268	1044	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	268	1044	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	292	1058	377	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	677	1055	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	268	1093	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	292	1101	386	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	686	1106	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	268	1152	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	292	1166	534	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	834	1163	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2	934	136	642	887	GroupSeparate	cap=card;floor=card column;grows=true;share=shrinks	-
part	settings-view/settings/cards/columns/column-2/machines	934	136	642	186	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-2/machines/card	934	166	642	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-1	934	166	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-1/label	958	174	533	42	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-2/machines/card/row-1/control	1491	182	65	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-2/machines/card/row-2	934	225	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-2/label	958	239	386	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-2/machines/card/row-2/control	1352	233	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-2/machines/card/row-3	934	274	642	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/machines/card/row-3/label	958	288	534	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-2/machines/card/row-3/control	1500	285	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-2/passwords	934	346	642	137	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-2/passwords/card	934	376	642	107	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-2/passwords/card/row-1	934	376	642	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-2/passwords/card/row-1/label	958	384	489	42	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-2/passwords/card/row-1/control	1447	392	109	26	-	share=fixed	15 minutes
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
part	settings-view/settings/cards/columns	268	136	808	1975	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	312	136	720	1975	GroupSeparate	cap=card;floor=card beside;grows=true;share=shrinks	-
part	settings-view/settings/cards/columns/column-1/appearance	312	136	720	224	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	312	166	720	194	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	312	166	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	336	174	405	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	749	182	259	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	312	225	720	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	336	233	612	60	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	956	250	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	312	302	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	336	310	612	42	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	956	318	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/font	312	384	720	186	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	312	414	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	312	414	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	336	428	569	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	905	425	107	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	312	463	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	336	471	540	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	876	479	136	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	312	522	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	336	536	464	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	808	530	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	312	594	720	186	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	312	624	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	312	624	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	336	632	594	42	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	930	640	82	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	312	683	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	336	697	464	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	808	691	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	312	732	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	336	746	612	20	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	956	743	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	312	804	720	186	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	312	834	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	312	834	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	336	842	612	42	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	956	850	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	312	893	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	336	907	496	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	840	904	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	312	942	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	336	956	612	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	956	953	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	312	1014	720	186	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	312	1044	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	312	1044	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	336	1058	455	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	799	1055	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	312	1093	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	336	1101	464	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	808	1106	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	312	1152	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	336	1166	612	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	956	1163	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	312	1224	720	186	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	312	1254	720	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	312	1254	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	336	1262	611	42	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	947	1270	65	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	312	1313	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	336	1327	464	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	808	1321	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	312	1362	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	336	1376	612	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	956	1373	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	312	1434	720	137	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	312	1464	720	107	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	312	1464	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	336	1472	567	42	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	903	1480	109	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	312	1523	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	336	1537	612	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	956	1534	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	312	1595	720	176	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	312	1625	720	146	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	312	1625	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	336	1639	464	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	808	1633	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	312	1674	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	336	1688	612	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	956	1685	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	312	1723	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	336	1737	495	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	839	1734	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	312	1795	720	165	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	312	1825	720	135	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	312	1825	720	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	336	1833	423	60	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	767	1850	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	312	1902	720	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	336	1910	612	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	956	1918	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	312	1984	720	127	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	312	2014	720	97	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	312	2014	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	336	2028	612	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	956	2025	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	312	2063	720	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	336	2077	511	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	855	2074	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	3	Preferred	700x800	Stage=3	-	Page	-	-
part	settings-view/title	24	0	652	56	Header	share=grows	Settings
part	settings-view/search	24	80	652	32	GroupRelated	-	-
part	settings-view/search/box	24	80	449	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	485	83	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	136	652	664	GroupSeparate	-	-
part	settings-view/settings/sections	24	136	652	68	RowList	share=grows	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	24	228	652	572	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	24	228	652	1975	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	24	228	652	1975	GroupSeparate	cap=card;share=grows	-
part	settings-view/settings/cards/columns/column-1/appearance	24	228	652	224	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	24	258	652	194	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	24	258	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	48	266	337	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	393	274	259	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	24	317	652	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	48	325	544	60	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	600	342	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	24	394	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	48	402	544	42	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	600	410	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/font	24	476	652	186	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	24	506	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	24	506	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	48	520	501	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	549	517	107	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	24	555	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	48	563	472	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	520	571	136	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	24	614	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	48	628	396	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	452	622	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	24	686	652	186	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	24	716	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	24	716	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	48	724	526	42	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	574	732	82	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	24	775	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	48	789	396	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	452	783	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	24	824	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	48	838	544	20	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	600	835	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	24	896	652	186	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	24	926	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	24	926	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	48	934	544	42	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	600	942	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	24	985	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	48	999	428	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	484	996	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	24	1034	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	48	1048	544	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	600	1045	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	24	1106	652	186	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	24	1136	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	24	1136	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	48	1150	387	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	443	1147	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	24	1185	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	48	1193	396	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	452	1198	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	24	1244	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	48	1258	544	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	600	1255	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	24	1316	652	186	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	24	1346	652	156	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	24	1346	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	48	1354	543	42	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	591	1362	65	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	24	1405	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	48	1419	396	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	452	1413	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	24	1454	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	48	1468	544	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	600	1465	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	24	1526	652	137	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	24	1556	652	107	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	24	1556	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	48	1564	499	42	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	547	1572	109	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	24	1615	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	48	1629	544	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	600	1626	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	24	1687	652	176	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	24	1717	652	146	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	24	1717	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	48	1731	396	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	452	1725	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	24	1766	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	48	1780	544	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	600	1777	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	24	1815	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	48	1829	427	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	483	1826	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	24	1887	652	165	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	24	1917	652	135	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	24	1917	652	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	48	1925	355	60	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	411	1942	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	24	1994	652	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	48	2002	544	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	600	2010	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	24	2076	652	127	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	24	2106	652	97	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	24	2106	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	48	2120	544	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	600	2117	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	24	2155	652	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	48	2169	443	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	499	2166	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	4	Preferred	360x352	Stage=4	-	Page	-	-
part	settings-view/title	24	0	312	56	Header	share=grows	Settings
part	settings-view/search	24	80	312	70	GroupRelated	-	-
part	settings-view/search/box	24	80	312	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	24	124	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	174	312	178	GroupSeparate	-	-
part	settings-view/settings/sections	24	174	312	32	RowList	overflow=scrolls sideways;share=grows	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	24	230	312	122	GroupSeparate	floorHeight=heading + setting-row;height=ranges;overflow=scrolls;share=grows	-
part	settings-view/settings/cards/columns	24	230	312	2489	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	24	230	312	2489	GroupSeparate	cap=card;share=grows	-
part	settings-view/settings/cards/columns/column-1/appearance	24	230	312	330	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	24	260	312	300	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	24	260	312	92	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	48	268	264	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	48	318	259	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	24	353	312	112	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	48	361	204	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	260	396	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	24	466	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	48	474	204	78	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	260	500	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/font	24	584	312	248	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	24	614	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	24	614	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	48	628	161	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	209	625	107	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	24	663	312	92	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	48	671	264	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	40	721	136	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	24	756	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	48	764	264	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	48	792	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	24	856	312	230	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	24	886	312	200	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	24	886	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	48	894	186	78	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	234	920	82	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	24	981	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	48	995	56	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	112	989	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	24	1030	312	56	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	48	1038	204	40	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	260	1045	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	24	1110	312	204	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	24	1140	312	174	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	24	1140	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	48	1148	204	60	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	260	1165	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	24	1217	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	48	1231	88	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	144	1228	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	24	1266	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	48	1280	204	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	260	1277	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	24	1338	312	248	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	24	1368	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	24	1368	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	48	1376	264	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	48	1404	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	24	1439	312	98	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	48	1447	264	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	48	1497	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	24	1538	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	48	1552	204	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	260	1549	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	24	1610	312	232	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	24	1640	312	202	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	24	1640	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	48	1648	203	60	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	251	1665	65	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	24	1717	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	48	1725	264	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	48	1753	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	24	1794	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	48	1808	204	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	260	1805	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	24	1866	312	189	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	24	1896	312	159	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	24	1896	312	110	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	48	1904	264	60	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	40	1972	109	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	24	2007	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	48	2021	204	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	260	2018	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	24	2079	312	226	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	24	2109	312	196	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	24	2109	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	48	2117	264	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	48	2145	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	24	2186	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	48	2200	204	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	260	2197	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	24	2235	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	48	2243	264	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	48	2271	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	24	2329	312	217	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	24	2359	312	187	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	24	2359	312	128	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	48	2367	264	78	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	48	2453	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	24	2488	312	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	48	2496	204	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	260	2504	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	24	2570	312	149	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	24	2600	312	119	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	24	2600	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	48	2614	204	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	260	2611	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	24	2649	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	48	2657	264	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	48	2685	153	26	-	share=fixed	Stable ¶ Nightly
frame	settings-view	5	Preferred	360x180	Stage=5	-	Page	height=ranges;overflow=scrolls	-
part	settings-view/title	24	0	312	56	Header	share=grows	Settings
part	settings-view/search	24	80	312	70	GroupRelated	-	-
part	settings-view/search/box	24	80	312	32	-	floor=search;grows=true;share=shrinks	Search settings
part	settings-view/search/changed	24	124	191	26	GroupRelated	-	Show changed only
part	settings-view/settings	24	174	312	2653	GroupSeparate	-	-
part	settings-view/settings/sections	24	174	312	140	RowList	share=grows	Appearance ¶ Font ¶ Profiles ¶ Keyboard ¶ Conversations ¶ Machines ¶ Passwords ¶ Projects ¶ Terminal pane ¶ About
part	settings-view/settings/cards	24	338	312	2489	GroupSeparate	share=grows	-
part	settings-view/settings/cards/columns	24	338	312	2489	GroupSeparate	-	-
part	settings-view/settings/cards/columns/column-1	24	338	312	2489	GroupSeparate	cap=card;share=grows	-
part	settings-view/settings/cards/columns/column-1/appearance	24	338	312	330	SettingsSection	-	Appearance
part	settings-view/settings/cards/columns/column-1/appearance/card	24	368	312	300	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1	24	368	312	92	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/label	48	376	264	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-1/control	48	426	259	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2	24	461	312	112	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/label	48	469	204	96	-	floor=label;grows=true;share=shrinks	Thicken text ¶ Draw normal text in semibold, for faces that look too thin, in Paper view, Text view and the terminal; bold text stays bold.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-2/control	260	504	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3	24	574	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/label	48	582	204	78	-	floor=label;grows=true;share=shrinks	Accent colour follows the tab ¶ The tab in front's colour, such as Claude's orange, becomes the accent colour of the window.
part	settings-view/settings/cards/columns/column-1/appearance/card/row-3/control	260	608	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/font	24	692	312	248	SettingsSection	-	Font
part	settings-view/settings/cards/columns/column-1/font/card	24	722	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1	24	722	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/font/card/row-1/label	48	736	161	20	-	floor=label;grows=true;share=shrinks	Interface font
part	settings-view/settings/cards/columns/column-1/font/card/row-1/control	209	733	107	26	-	share=fixed	Open Sans
part	settings-view/settings/cards/columns/column-1/font/card/row-2	24	771	312	92	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-2/label	48	779	264	42	-	floor=label;grows=true;share=shrinks	Terminal font ¶ Used in the terminal pane and in code blocks.
part	settings-view/settings/cards/columns/column-1/font/card/row-2/control	40	829	136	26	-	share=fixed	JetBrains Mono
part	settings-view/settings/cards/columns/column-1/font/card/row-3	24	864	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/font/card/row-3/label	48	872	264	20	-	floor=label;grows=true;share=shrinks	Terminal font size
part	settings-view/settings/cards/columns/column-1/font/card/row-3/control	48	900	200	32	-	share=fixed	14
part	settings-view/settings/cards/columns/column-1/profiles	24	964	312	230	SettingsSection	-	Profiles
part	settings-view/settings/cards/columns/column-1/profiles/card	24	994	312	200	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1	24	994	312	94	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/label	48	1002	186	78	-	floor=label;grows=true;share=shrinks	Default profile ¶ A profile says how a new tab starts: which AI tool, on which machine, in which folder.
part	settings-view/settings/cards/columns/column-1/profiles/card/row-1/control	234	1028	82	26	-	share=fixed	Claude
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2	24	1089	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/label	48	1103	56	20	-	floor=label;grows=true;share=shrinks	Start in
part	settings-view/settings/cards/columns/column-1/profiles/card/row-2/control	112	1097	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3	24	1138	312	56	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/label	48	1146	204	40	-	floor=label;grows=true;share=shrinks	Ask before closing a running tab
part	settings-view/settings/cards/columns/column-1/profiles/card/row-3/control	260	1153	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard	24	1218	312	204	SettingsSection	-	Keyboard
part	settings-view/settings/cards/columns/column-1/keyboard/card	24	1248	312	174	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1	24	1248	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/label	48	1256	204	60	-	floor=label;grows=true;share=shrinks	Typing focus follows mouse ¶ The split under the pointer takes the keyboard, without a click.
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-1/control	260	1273	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2	24	1325	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/label	48	1339	88	20	-	floor=label;grows=true;share=shrinks	Send with
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-2/control	144	1336	168	26	-	share=fixed	Enter ¶ Ctrl+Enter
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3	24	1374	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/label	48	1388	204	20	-	floor=label;grows=true;share=shrinks	Copy on select
part	settings-view/settings/cards/columns/column-1/keyboard/card/row-3/control	260	1385	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/conversations	24	1446	312	248	SettingsSection	-	Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card	24	1476	312	218	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1	24	1476	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/label	48	1484	264	20	-	floor=label;grows=true;share=shrinks	Open conversations in
part	settings-view/settings/cards/columns/column-1/conversations/card/row-1/control	48	1512	209	26	-	share=fixed	Paper ¶ Text ¶ Source
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2	24	1547	312	98	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/label	48	1555	264	42	-	floor=label;grows=true;share=shrinks	Conversations folder ¶ Each conversation gets a folder of its own here.
part	settings-view/settings/cards/columns/column-1/conversations/card/row-2/control	48	1605	200	32	-	share=fixed	~/Conversations
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3	24	1646	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/label	48	1660	204	20	-	floor=label;grows=true;share=shrinks	Show thinking
part	settings-view/settings/cards/columns/column-1/conversations/card/row-3/control	260	1657	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/machines	24	1718	312	232	SettingsSection	-	Machines
part	settings-view/settings/cards/columns/column-1/machines/card	24	1748	312	202	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1	24	1748	312	76	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/label	48	1756	203	60	-	floor=label;grows=true;share=shrinks	Default machine ¶ Where a new tab runs unless its profile says otherwise.
part	settings-view/settings/cards/columns/column-1/machines/card/row-1/control	251	1773	65	26	-	share=fixed	pine
part	settings-view/settings/cards/columns/column-1/machines/card/row-2	24	1825	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/label	48	1833	264	20	-	floor=label;grows=true;share=shrinks	User name
part	settings-view/settings/cards/columns/column-1/machines/card/row-2/control	48	1861	200	32	-	share=fixed	robin
part	settings-view/settings/cards/columns/column-1/machines/card/row-3	24	1902	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/label	48	1916	204	20	-	floor=label;grows=true;share=shrinks	Connect when the app starts
part	settings-view/settings/cards/columns/column-1/machines/card/row-3/control	260	1913	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/passwords	24	1974	312	189	SettingsSection	-	Passwords
part	settings-view/settings/cards/columns/column-1/passwords/card	24	2004	312	159	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1	24	2004	312	110	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/label	48	2012	264	60	-	floor=label;grows=true;share=shrinks	Lock after ¶ The password store closes when the app has been idle this long.
part	settings-view/settings/cards/columns/column-1/passwords/card/row-1/control	40	2080	109	26	-	share=fixed	15 minutes
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2	24	2115	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/label	48	2129	204	20	-	floor=label;grows=true;share=shrinks	Ask before filling a password
part	settings-view/settings/cards/columns/column-1/passwords/card/row-2/control	260	2126	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects	24	2187	312	226	SettingsSection	-	Projects
part	settings-view/settings/cards/columns/column-1/projects/card	24	2217	312	196	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1	24	2217	312	76	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/label	48	2225	264	20	-	floor=label;grows=true;share=shrinks	Projects folder
part	settings-view/settings/cards/columns/column-1/projects/card/row-1/control	48	2253	200	32	-	share=fixed	~/Code
part	settings-view/settings/cards/columns/column-1/projects/card/row-2	24	2294	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/label	48	2308	204	20	-	floor=label;grows=true;share=shrinks	Show archived projects
part	settings-view/settings/cards/columns/column-1/projects/card/row-2/control	260	2305	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3	24	2343	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/label	48	2351	264	20	-	floor=label;grows=true;share=shrinks	Sort projects by
part	settings-view/settings/cards/columns/column-1/projects/card/row-3/control	48	2379	169	26	-	share=fixed	Name ¶ Last used
part	settings-view/settings/cards/columns/column-1/terminal-pane	24	2437	312	217	SettingsSection	-	Terminal pane
part	settings-view/settings/cards/columns/column-1/terminal-pane/card	24	2467	312	187	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1	24	2467	312	128	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/label	48	2475	264	78	-	floor=label;grows=true;share=shrinks	Terminal position ¶ Automatic: beside the conversation when there is room for it and 80 columns, else under the composer.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-1/control	48	2561	241	26	-	share=fixed	Automatic ¶ Below ¶ Right
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2	24	2596	312	58	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/label	48	2604	204	42	-	floor=label;grows=true;share=shrinks	Show pane borders ¶ A line around each split.
part	settings-view/settings/cards/columns/column-1/terminal-pane/card/row-2/control	260	2612	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about	24	2678	312	149	SettingsSection	-	About
part	settings-view/settings/cards/columns/column-1/about/card	24	2708	312	119	SettingsCard	-	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1	24	2708	312	48	SettingRow	ownRoot=true;stage=1	-
part	settings-view/settings/cards/columns/column-1/about/card/row-1/label	48	2722	204	20	-	floor=label;grows=true;share=shrinks	Check for updates
part	settings-view/settings/cards/columns/column-1/about/card/row-1/control	260	2719	52	26	-	share=fixed	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2	24	2757	312	70	SettingRow	ownRoot=true;stage=2	-
part	settings-view/settings/cards/columns/column-1/about/card/row-2/label	48	2765	264	20	-	floor=label;grows=true;share=shrinks	Release channel
part	settings-view/settings/cards/columns/column-1/about/card/row-2/control	48	2793	153	26	-	share=fixed	Stable ¶ Nightly
frame	setting-row	1	Preferred	520x76	Stage=1;Place=Card;State=Changed	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	235	60	-	floor=label;grows=true;share=shrinks	Paper font ¶ The typeface conversations are set in on paper.
part	setting-row/label/changed	101	15	6	6	-	share=fixed	-
part	setting-row/control	259	25	241	26	-	share=fixed	New Computer Modern (LaTeX)
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card;State=Changed	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Paper font ¶ The typeface conversations are set in on paper.
part	setting-row/label/changed	101	15	6	6	-	share=fixed	-
part	setting-row/control	16	58	241	26	-	share=fixed	New Computer Modern (LaTeX)
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Card;State=Unlinked	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	256	42	-	floor=label;grows=true;share=shrinks	Paper text size ¶ The size of a conversation's text on paper.
part	setting-row/use-shared	280	13	108	32	-	share=fixed	Use shared
part	setting-row/control	388	16	72	26	-	share=fixed	20 px
part	setting-row/chain	475	16	26	26	-	share=fixed	-
frame	setting-row	2	Preferred	340x98	Stage=2;Place=Card;State=Unlinked	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Paper text size ¶ The size of a conversation's text on paper.
part	setting-row/use-shared	8	58	108	32	-	share=fixed	Use shared
part	setting-row/control	116	61	72	26	-	share=fixed	20 px
part	setting-row/chain	203	61	26	26	-	share=fixed	-
frame	setting-row	3	Preferred	240x116	Stage=3;Place=Card;State=Unlinked	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	192	60	-	floor=label;grows=true;share=shrinks	Paper text size ¶ The size of a conversation's text on paper.
part	setting-row/strip	24	76	192	32	-	overflow=scrolls sideways;share=grows	-
part	setting-row/strip/use-shared	24	76	108	32	-	share=fixed	Use shared
part	setting-row/strip/control	132	79	72	26	-	share=fixed	20 px
part	setting-row/strip/chain	219	79	26	26	-	share=fixed	-
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Card;State=Highlighted	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	202	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	234	16	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card;State=Highlighted	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	24	58	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	1	Preferred	520x58	Stage=1;Place=Card;State=Searched	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	202	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	234	16	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
frame	setting-row	2	Preferred	340x92	Stage=2;Place=Card;State=Searched	-	SettingRow	ownRoot=true	-
part	setting-row/label	24	8	292	42	-	floor=label;grows=true;share=shrinks	Theme ¶ Light or dark, or as the system is.
part	setting-row/control	24	58	262	26	-	share=fixed	Light ¶ Dark ¶ Match desktop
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
