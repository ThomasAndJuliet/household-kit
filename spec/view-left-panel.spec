# page	View: Left panel
# source	8cae14ede4d03df679b00697b88d6a6245b2f355a5d6ddf72a80138b79fc3ad3
# tool	figcraft-cli 0.21.0
frame	header	1	Preferred	362x46	Stage=1	-	Toolbar	ownRoot=true;share=grows	-
part	header/toggle	0	7	32	32	-	share=fixed	-
part	header/doors	32	0	330	46	Toolbar	share=fixed	-
part	header/doors/open	32	0	47	46	-	-	Open
part	header/doors/conversations	79	0	96	46	-	-	Conversations
part	header/doors/shared	175	0	56	46	-	-	Shared
part	header/doors/projects	231	0	61	46	-	-	Projects
part	header/doors/machines	292	0	70	46	-	-	Machines
frame	header	2	Preferred	232x32	Stage=2	-	Toolbar	ownRoot=true;share=grows	-
part	header/toggle	0	0	32	32	-	share=fixed	-
part	header/doors	32	0	200	32	Toolbar	share=fixed	-
part	header/doors/open	32	0	40	32	-	-	-
part	header/doors/conversations	72	0	40	32	-	-	-
part	header/doors/shared	112	0	40	32	-	-	-
part	header/doors/projects	152	0	40	32	-	-	-
part	header/doors/machines	192	0	40	32	-	-	-
frame	machine-row	1	Preferred	362x38	Stage=1;Pointer=Rest	-	DenseRow	ownRoot=true	CPU 97% · Memory 53% ¶ · ¶ 2 CI jobs
part	machine-row/label	32	0	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	machine-row/actions	330	3	32	32	Toolbar	share=fixed	-
frame	machine-row	1	Preferred	362x38	Stage=1;Pointer=Hovered	-	DenseRow	ownRoot=true	CPU 97% · Memory 53% ¶ · ¶ 2 CI jobs
part	machine-row/label	32	0	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	machine-row/actions	330	3	32	32	Toolbar	share=fixed	-
frame	machine-row	2	Preferred	232x56	Stage=2;Pointer=Rest	-	DenseRow	ownRoot=true	CPU 97% · Memory 53% ¶ 2 CI jobs
part	machine-row/label	32	0	160	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	machine-row/actions	200	12	32	32	Toolbar	share=fixed	-
frame	machine-row	2	Preferred	232x56	Stage=2;Pointer=Hovered	-	DenseRow	ownRoot=true	CPU 97% · Memory 53% ¶ 2 CI jobs
part	machine-row/label	32	0	160	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	machine-row/actions	200	12	32	32	Toolbar	share=fixed	-
frame	left-panel	1	Preferred	386x800	-	doorsWaiting=Open,Machines;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/open	12	70	362	718	GroupRelated	share=grows	-
part	left-panel/open/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	70	286	32	-	share=grows	New session
part	left-panel/open/above/tools	310	70	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	114	362	674	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/list/tabs	12	114	362	278	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	114	362	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	136	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-1/mark	20	178	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	140	250	92	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Claude · pine · household-kit · ~/Code/household-kit · feat/layout ¶ Reading the six row builders; the title floor is the label floor, so the row has two stages at the panel's widths. Drawing the component set next.
part	left-panel/open/list/tabs/row-1/trailing	302	170	64	32	-	share=fixed	Working
part	left-panel/open/list/tabs/row-2	12	240	362	102	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	244	250	94	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ Codex · pine · cosmic-term · ~/Code/cosmic-term · main ¶ I would like to run cargo test -p household-widgets --features content. May I?
part	left-panel/open/list/tabs/row-2/trailing	302	275	64	32	-	share=fixed	Approval
part	left-panel/open/list/tabs/row-3	12	346	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-3/mark	20	361	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	350	250	38	-	floor=label;grows=true;share=shrinks	zsh ¶ Terminal · pine · ~/Code
part	left-panel/open/list/tabs/row-3/trailing	302	353	64	32	-	share=fixed	Idle
part	left-panel/open/list/running	12	416	362	418	RowList	-	-
part	left-panel/open/list/running/small-heading	12	416	362	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	438	362	120	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-1/mark	20	490	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	442	250	112	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ Claude · elm · atlas · ~/Code/atlas · chapter ¶ The second chapter now reads well without the long aside. I rewrote section 4.3 to match it and the build is clean; the remaining question is whether the map in 4.5 is needed.
part	left-panel/open/list/running/row-1/trailing	302	482	64	32	-	share=fixed	Finished
part	left-panel/open/list/running/row-2	12	562	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-2/mark	20	604	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	566	250	92	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Codex · willow · ~/Pots ¶ Which of the three photographs should be the front view? The handle hides the rim in the second.
part	left-panel/open/list/running/row-2/trailing	302	596	64	32	-	share=fixed	Waiting
part	left-panel/open/list/running/row-3	12	666	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-3/mark	20	699	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	670	250	74	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Claude · pine · desktop-files · ~/desktop-files · main ¶ Checking the timer's last three runs against the log.
part	left-panel/open/list/running/row-3/trailing	302	691	64	32	-	share=fixed	Working
part	left-panel/open/list/running/row-4	12	752	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-4/mark	20	785	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	756	250	74	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ Claude · elm · tides · ~/Code/tides · week ¶ The week view now takes its days from the plan; nothing is waiting on me.
part	left-panel/open/list/running/row-4/trailing	302	777	64	32	-	share=fixed	Idle
part	left-panel/open/list/unavailable	12	858	362	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	858	362	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	880	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/unavailable/row-1/mark	20	895	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	884	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ Codex · elm · ~/Documents/Atlas
part	left-panel/open/list/unavailable/row-1/trailing	302	887	64	32	-	share=fixed	History
frame	left-panel	1	Preferred	386x800	-	doorsWaiting=Open,Machines;open=Conversations	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/conversations	12	70	362	718	GroupRelated	share=grows	-
part	left-panel/conversations/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/conversations/above/search	12	70	318	32	-	share=grows	Search
part	left-panel/conversations/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/conversations/list	12	114	362	674	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/conversations/list/pinned	12	114	362	208	RowList	-	-
part	left-panel/conversations/list/pinned/small-heading	12	114	362	18	-	share=grows	Pinned
part	left-panel/conversations/list/pinned/row-1	12	136	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/pinned/row-1/mark	20	161	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-1/text	44	140	250	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	left-panel/conversations/list/pinned/row-1/trailing	302	153	64	32	-	share=fixed	2 h
part	left-panel/conversations/list/pinned/row-2	12	206	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/pinned/row-2/mark	20	221	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-2/text	44	210	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ ~/Code/household-kit · Claude · tests pass
part	left-panel/conversations/list/pinned/row-2/trailing	302	213	64	32	-	share=fixed	5 min
part	left-panel/conversations/list/pinned/row-2/trailing/controls	302	213	64	32	-	-	-
part	left-panel/conversations/list/pinned/row-2/trailing/controls/pin	302	213	32	32	-	-	-
part	left-panel/conversations/list/pinned/row-2/trailing/controls/archive	334	213	32	32	-	-	-
part	left-panel/conversations/list/pinned/row-3	12	256	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/pinned/row-3/mark	20	281	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-3/text	44	260	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ ~/Code/cosmic-term · Codex · on pine
part	left-panel/conversations/list/pinned/row-3/trailing	302	273	64	32	-	share=fixed	1 d
part	left-panel/conversations/list/recent	12	346	362	494	RowList	-	-
part	left-panel/conversations/list/recent/small-heading	12	346	362	18	-	share=grows	Recent
part	left-panel/conversations/list/recent/row-1	12	368	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-1/mark	20	383	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-1/text	44	372	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ ~/Code/cosmic-term · Claude
part	left-panel/conversations/list/recent/row-1/trailing	302	375	64	32	-	share=fixed	12 min
part	left-panel/conversations/list/recent/row-2	12	418	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-2/mark	20	443	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-2/text	44	422	250	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm
part	left-panel/conversations/list/recent/row-2/trailing	302	435	64	32	-	share=fixed	40 min
part	left-panel/conversations/list/recent/row-3	12	488	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-3/mark	20	503	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-3/text	44	492	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ ~/Pots · Codex · on willow
part	left-panel/conversations/list/recent/row-3/trailing	302	495	64	32	-	share=fixed	3 h
part	left-panel/conversations/list/recent/row-4	12	538	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-4/mark	20	553	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-4/text	44	542	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ ~/Code/tides · Claude · on elm
part	left-panel/conversations/list/recent/row-4/trailing	302	545	64	32	-	share=fixed	5 h
part	left-panel/conversations/list/recent/row-5	12	588	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-5/mark	20	603	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-5/text	44	592	250	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ ~/desktop-files · Claude · on pine
part	left-panel/conversations/list/recent/row-5/trailing	302	595	64	32	-	share=fixed	1 d
part	left-panel/conversations/list/recent/row-6	12	638	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-6/mark	20	663	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-6/text	44	642	250	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots ¶ ~/Code/household-ui · Claude
part	left-panel/conversations/list/recent/row-6/trailing	302	655	64	32	-	share=fixed	2 d
part	left-panel/conversations/list/recent/row-7	12	708	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-7/mark	20	723	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-7/text	44	712	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm
part	left-panel/conversations/list/recent/row-7/trailing	302	715	64	32	-	share=fixed	3 d
part	left-panel/conversations/list/recent/row-8	12	758	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-8/mark	20	773	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-8/text	44	762	250	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow ¶ ~/Code/household-kit · Claude
part	left-panel/conversations/list/recent/row-8/trailing	302	765	64	32	-	share=fixed	4 d
part	left-panel/conversations/list/recent/more	12	808	362	32	Toolbar	share=grows	Show 20 more
part	left-panel/conversations/list/disclosure-line	12	864	362	32	-	-	2
part	left-panel/conversations/list/disclosure-line/label	44	870	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
frame	left-panel	1	Preferred	386x800	-	doorsWaiting=Open,Machines;open=Shared	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/shared	12	70	362	718	GroupRelated	share=grows	-
part	left-panel/shared/list	12	70	362	718	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/shared/list/with-you	12	70	362	188	RowList	-	-
part	left-panel/shared/list/with-you/small-heading	12	70	362	18	-	share=grows	Shared with you
part	left-panel/shared/list/with-you/row-1	12	92	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-1/mark	20	107	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-1/text	44	96	250	38	-	floor=label;grows=true;share=shrinks	Parser for the hub catalogue ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-1/trailing	302	99	64	32	-	share=fixed	Working
part	left-panel/shared/list/with-you/row-2	12	142	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-2/mark	20	157	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-2/text	44	146	250	38	-	floor=label;grows=true;share=shrinks	Train schedule for January ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-2/trailing	302	149	64	32	-	share=fixed	Idle
part	left-panel/shared/list/with-you/row-3	12	192	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-3/mark	20	217	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-3/text	44	196	250	58	-	floor=label;grows=true;share=shrinks	Runner images for the household apps ¶ Sam · elm
part	left-panel/shared/list/with-you/row-3/trailing	302	209	64	32	-	share=fixed	Offline
part	left-panel/shared/list/by-you	12	282	362	168	RowList	-	-
part	left-panel/shared/list/by-you/small-heading	12	282	362	18	-	share=grows	Shared by you
part	left-panel/shared/list/by-you/row-1	12	304	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-1/mark	20	319	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-1/text	44	308	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ on pine
part	left-panel/shared/list/by-you/row-1/trailing	302	311	64	32	-	share=fixed	Working
part	left-panel/shared/list/by-you/row-2	12	354	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-2/mark	20	369	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-2/text	44	358	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ on elm
part	left-panel/shared/list/by-you/row-2/trailing	302	361	64	32	-	share=fixed	Idle
part	left-panel/shared/list/by-you/row-3	12	404	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-3/mark	20	419	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-3/text	44	408	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ on willow
part	left-panel/shared/list/by-you/row-3/trailing	302	411	64	32	-	share=fixed	Offline
frame	left-panel	1	Preferred	386x800	-	doorsWaiting=Open,Machines;open=Projects	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/projects	12	70	362	718	GroupRelated	share=grows	-
part	left-panel/projects/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/projects/above/search	12	70	318	32	-	share=grows	Search
part	left-panel/projects/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/projects/list	12	114	362	674	GroupRelated	floorHeight=project-line;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/projects/list/praetorium	12	114	362	310	RowList	-	-
part	left-panel/projects/list/praetorium/project-line	12	114	362	32	-	share=grows	Praetorium ¶ 14
part	left-panel/projects/list/praetorium/start	12	150	362	32	Toolbar	share=grows;structure=wrap	New conversation ¶ Terminal
part	left-panel/projects/list/praetorium/row-1	12	186	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-1/mark	20	201	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-1/text	44	190	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ settings · Claude · on pine
part	left-panel/projects/list/praetorium/row-1/trailing	302	193	64	32	-	share=fixed	12 min
part	left-panel/projects/list/praetorium/row-2	12	236	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-2/mark	20	261	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-2/text	44	240	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ main · Codex · on pine
part	left-panel/projects/list/praetorium/row-2/trailing	302	253	64	32	-	share=fixed	1 d
part	left-panel/projects/list/praetorium/row-3	12	306	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-3/mark	20	321	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-3/text	44	310	250	38	-	floor=label;grows=true;share=shrinks	Machines tab: what Specula says ¶ main · Claude · on elm
part	left-panel/projects/list/praetorium/row-3/trailing	302	313	64	32	-	share=fixed	6 d
part	left-panel/projects/list/praetorium/disclosure-line-1	12	356	362	32	-	-	11
part	left-panel/projects/list/praetorium/disclosure-line-1/label	44	362	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Earlier conversations
part	left-panel/projects/list/praetorium/disclosure-line-2	12	392	362	32	-	-	4
part	left-panel/projects/list/praetorium/disclosure-line-2/label	44	398	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Worktrees
part	left-panel/projects/list/project-line-1	12	436	362	32	-	share=grows	household-kit ¶ 6
part	left-panel/projects/list/project-line-2	12	480	362	32	-	share=grows	Atlas ¶ 23
part	left-panel/projects/list/project-line-3	12	524	362	32	-	share=grows	household-ui ¶ 9
part	left-panel/projects/list/project-line-4	12	568	362	32	-	share=grows	Cerea ¶ 5
part	left-panel/projects/list/project-line-5	12	612	362	32	-	share=grows	tides ¶ 4
part	left-panel/projects/list/project-line-6	12	656	362	32	-	share=grows	desktop-files ¶ 3
part	left-panel/projects/list/project-line-7	12	700	362	32	-	share=grows	Pots ¶ 2
frame	left-panel	1	Preferred	386x800	-	doorsWaiting=Open,Machines;open=Machines	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/machines	12	70	362	718	GroupRelated	height=ranges;overflow=scrolls;share=grows	-
part	left-panel/machines/list	12	70	362	350	GroupSeparate	-	-
part	left-panel/machines/list/online	12	70	362	180	RowList	-	-
part	left-panel/machines/list/online/small-heading	12	70	362	18	-	share=grows	Online
part	left-panel/machines/list/online/row-1	12	92	362	38	DenseRow	ownRoot=true;stage=1	CPU 12% · Memory 48% ¶ · ¶ disk 61%
part	left-panel/machines/list/online/row-1/label	44	92	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	pine, this machine
part	left-panel/machines/list/online/row-1/actions	342	95	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/online/row-2	12	134	362	38	DenseRow	ownRoot=true;stage=1	CPU 97% · Memory 53% ¶ · ¶ 2 CI jobs
part	left-panel/machines/list/online/row-2/label	44	134	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	left-panel/machines/list/online/row-2/actions	342	137	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/online/warning-line	12	176	362	32	-	share=grows	Backup is 26 hours old
part	left-panel/machines/list/online/row-3	12	212	362	38	DenseRow	ownRoot=true;stage=1	CPU 4% · Memory 31% ¶ · ¶ disk 40%
part	left-panel/machines/list/online/row-3/label	44	212	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	cedar
part	left-panel/machines/list/online/row-3/actions	342	215	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/offline	12	274	362	90	RowList	-	-
part	left-panel/machines/list/offline/small-heading	12	274	362	18	-	share=grows	Offline
part	left-panel/machines/list/offline/row-1	12	296	362	32	DenseRow	ownRoot=true;stage=1	3 h ago
part	left-panel/machines/list/offline/row-1/label	44	302	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	willow
part	left-panel/machines/list/offline/row-2	12	332	362	32	DenseRow	ownRoot=true;stage=1	2 d ago
part	left-panel/machines/list/offline/row-2/label	44	338	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	d59500
part	left-panel/machines/list/specula	12	388	362	32	Toolbar	share=grows	Open Specula
frame	left-panel	1	Preferred	256x800	-	doorsWaiting=Open,Machines;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	232	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	40	32	-	-	-
part	left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	left-panel/header/doors/shared	124	12	40	32	-	-	-
part	left-panel/header/doors/projects	164	12	40	32	-	-	-
part	left-panel/header/doors/machines	204	12	40	32	-	-	-
part	left-panel/open	12	56	232	732	GroupRelated	share=grows	-
part	left-panel/open/above	12	56	232	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	56	156	32	-	share=grows	New session
part	left-panel/open/above/tools	180	56	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	100	232	688	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/list/tabs	12	100	232	296	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	100	232	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	122	232	100	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/tabs/row-1/mark	20	164	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	126	192	92	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Reading the six row builders; the title floor is the label floor, so the row has two stages at the panel's widths. Drawing the component set next.
part	left-panel/open/list/tabs/row-1/text/detail	44	146	192	18	-	share=grows	Claude · pine · household-kit · ~/Code/household-kit · feat/layout ¶ Working
part	left-panel/open/list/tabs/row-2	12	226	232	120	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/tabs/row-2/mark	20	278	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	230	192	112	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ I would like to run cargo test -p household-widgets --features content. May I?
part	left-panel/open/list/tabs/row-2/text/detail	44	270	192	18	-	share=grows	Codex · pine · cosmic-term · ~/Code/cosmic-term · main ¶ Approval
part	left-panel/open/list/tabs/row-3	12	350	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/tabs/row-3/mark	20	365	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	354	192	38	-	floor=label;grows=true;share=shrinks	zsh
part	left-panel/open/list/tabs/row-3/text/detail	44	374	192	18	-	share=grows	Terminal · pine · ~/Code ¶ Idle
part	left-panel/open/list/running	12	420	232	436	RowList	-	-
part	left-panel/open/list/running/small-heading	12	420	232	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	442	232	120	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/running/row-1/mark	20	494	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	446	192	112	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ The second chapter now reads well without the long aside. I rewrote section 4.3 to match it and the build is clean; the remaining question is whether the map in 4.5 is needed.
part	left-panel/open/list/running/row-1/text/detail	44	486	192	18	-	share=grows	Claude · elm · atlas · ~/Code/atlas · chapter ¶ Finished
part	left-panel/open/list/running/row-2	12	566	232	100	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/running/row-2/mark	20	608	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	570	192	92	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Which of the three photographs should be the front view? The handle hides the rim in the second.
part	left-panel/open/list/running/row-2/text/detail	44	590	192	18	-	share=grows	Codex · willow · ~/Pots ¶ Waiting
part	left-panel/open/list/running/row-3	12	670	232	82	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/running/row-3/mark	20	703	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	674	192	74	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Checking the timer's last three runs against the log.
part	left-panel/open/list/running/row-3/text/detail	44	694	192	18	-	share=grows	Claude · pine · desktop-files · ~/desktop-files · main ¶ Working
part	left-panel/open/list/running/row-4	12	756	232	100	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/running/row-4/mark	20	798	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	760	192	92	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ The week view now takes its days from the plan; nothing is waiting on me.
part	left-panel/open/list/running/row-4/text/detail	44	780	192	18	-	share=grows	Claude · elm · tides · ~/Code/tides · week ¶ Idle
part	left-panel/open/list/unavailable	12	880	232	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	880	232	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	902	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/open/list/unavailable/row-1/mark	20	917	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	906	192	38	-	floor=label;grows=true;share=shrinks	Garden seed order
part	left-panel/open/list/unavailable/row-1/text/detail	44	926	192	18	-	share=grows	Codex · elm · ~/Documents/Atlas ¶ History
frame	left-panel	1	Preferred	256x800	-	doorsWaiting=Open,Machines;open=Conversations	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	232	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	40	32	-	-	-
part	left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	left-panel/header/doors/shared	124	12	40	32	-	-	-
part	left-panel/header/doors/projects	164	12	40	32	-	-	-
part	left-panel/header/doors/machines	204	12	40	32	-	-	-
part	left-panel/conversations	12	56	232	732	GroupRelated	share=grows	-
part	left-panel/conversations/above	12	56	232	32	GroupRelated	height=fixed	-
part	left-panel/conversations/above/search	12	56	188	32	-	share=grows	Search
part	left-panel/conversations/above/tools	212	56	32	32	Toolbar	share=fixed	-
part	left-panel/conversations/list	12	100	232	688	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/conversations/list/pinned	12	100	232	208	RowList	-	-
part	left-panel/conversations/list/pinned/small-heading	12	100	232	18	-	share=grows	Pinned
part	left-panel/conversations/list/pinned/row-1	12	122	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/pinned/row-1/mark	20	147	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-1/text	44	126	192	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins
part	left-panel/conversations/list/pinned/row-1/text/detail	44	166	192	18	-	share=grows	~/Code/atlas · Claude · on elm ¶ 2 h
part	left-panel/conversations/list/pinned/row-2	12	192	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/pinned/row-2/mark	20	207	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-2/text	44	196	192	38	-	floor=label;grows=true;share=shrinks	Household layout engine
part	left-panel/conversations/list/pinned/row-2/text/detail	44	216	192	18	-	share=grows	~/Code/household-kit · Claude · tests pass ¶ 5 min
part	left-panel/conversations/list/pinned/row-3	12	242	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/pinned/row-3/mark	20	267	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-3/text	44	246	192	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes
part	left-panel/conversations/list/pinned/row-3/text/detail	44	286	192	18	-	share=grows	~/Code/cosmic-term · Codex · on pine ¶ 1 d
part	left-panel/conversations/list/recent	12	332	232	494	RowList	-	-
part	left-panel/conversations/list/recent/small-heading	12	332	232	18	-	share=grows	Recent
part	left-panel/conversations/list/recent/row-1	12	354	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-1/mark	20	369	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-1/text	44	358	192	38	-	floor=label;grows=true;share=shrinks	Settings page stages
part	left-panel/conversations/list/recent/row-1/text/detail	44	378	192	18	-	share=grows	~/Code/cosmic-term · Claude ¶ 12 min
part	left-panel/conversations/list/recent/row-2	12	404	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-2/mark	20	429	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-2/text	44	408	192	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked
part	left-panel/conversations/list/recent/row-2/text/detail	44	448	192	18	-	share=grows	~/Documents/Atlas · Claude · on elm ¶ 40 min
part	left-panel/conversations/list/recent/row-3	12	474	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-3/mark	20	489	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-3/text	44	478	192	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos
part	left-panel/conversations/list/recent/row-3/text/detail	44	498	192	18	-	share=grows	~/Pots · Codex · on willow ¶ 3 h
part	left-panel/conversations/list/recent/row-4	12	524	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-4/mark	20	539	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-4/text	44	528	192	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view
part	left-panel/conversations/list/recent/row-4/text/detail	44	548	192	18	-	share=grows	~/Code/tides · Claude · on elm ¶ 5 h
part	left-panel/conversations/list/recent/row-5	12	574	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-5/mark	20	589	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-5/text	44	578	192	38	-	floor=label;grows=true;share=shrinks	Backups on pine
part	left-panel/conversations/list/recent/row-5/text/detail	44	598	192	18	-	share=grows	~/desktop-files · Claude · on pine ¶ 1 d
part	left-panel/conversations/list/recent/row-6	12	624	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-6/mark	20	649	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-6/text	44	628	192	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots
part	left-panel/conversations/list/recent/row-6/text/detail	44	668	192	18	-	share=grows	~/Code/household-ui · Claude ¶ 2 d
part	left-panel/conversations/list/recent/row-7	12	694	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-7/mark	20	709	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-7/text	44	698	192	38	-	floor=label;grows=true;share=shrinks	Garden seed order
part	left-panel/conversations/list/recent/row-7/text/detail	44	718	192	18	-	share=grows	~/Documents/Atlas · Codex · on elm ¶ 3 d
part	left-panel/conversations/list/recent/row-8	12	744	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/conversations/list/recent/row-8/mark	20	759	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-8/text	44	748	192	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow
part	left-panel/conversations/list/recent/row-8/text/detail	44	768	192	18	-	share=grows	~/Code/household-kit · Claude ¶ 4 d
part	left-panel/conversations/list/recent/more	12	794	232	32	Toolbar	share=grows	Show 20 more
part	left-panel/conversations/list/disclosure-line	12	850	232	32	-	-	2
part	left-panel/conversations/list/disclosure-line/label	44	856	151	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
frame	left-panel	1	Preferred	256x800	-	doorsWaiting=Open,Machines;open=Shared	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	232	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	40	32	-	-	-
part	left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	left-panel/header/doors/shared	124	12	40	32	-	-	-
part	left-panel/header/doors/projects	164	12	40	32	-	-	-
part	left-panel/header/doors/machines	204	12	40	32	-	-	-
part	left-panel/shared	12	56	232	732	GroupRelated	share=grows	-
part	left-panel/shared/list	12	56	232	732	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/shared/list/with-you	12	56	232	188	RowList	-	-
part	left-panel/shared/list/with-you/small-heading	12	56	232	18	-	share=grows	Shared with you
part	left-panel/shared/list/with-you/row-1	12	78	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/shared/list/with-you/row-1/mark	20	93	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-1/text	44	82	192	38	-	floor=label;grows=true;share=shrinks	Parser for the hub catalogue
part	left-panel/shared/list/with-you/row-1/text/detail	44	102	192	18	-	share=grows	Sam · cedar ¶ Working
part	left-panel/shared/list/with-you/row-2	12	128	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/shared/list/with-you/row-2/mark	20	143	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-2/text	44	132	192	38	-	floor=label;grows=true;share=shrinks	Train schedule for January
part	left-panel/shared/list/with-you/row-2/text/detail	44	152	192	18	-	share=grows	Sam · cedar ¶ Idle
part	left-panel/shared/list/with-you/row-3	12	178	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/shared/list/with-you/row-3/mark	20	203	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-3/text	44	182	192	58	-	floor=label;grows=true;share=shrinks	Runner images for the household apps
part	left-panel/shared/list/with-you/row-3/text/detail	44	222	192	18	-	share=grows	Sam · elm ¶ Offline
part	left-panel/shared/list/by-you	12	268	232	168	RowList	-	-
part	left-panel/shared/list/by-you/small-heading	12	268	232	18	-	share=grows	Shared by you
part	left-panel/shared/list/by-you/row-1	12	290	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/shared/list/by-you/row-1/mark	20	305	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-1/text	44	294	192	38	-	floor=label;grows=true;share=shrinks	Household layout engine
part	left-panel/shared/list/by-you/row-1/text/detail	44	314	192	18	-	share=grows	on pine ¶ Working
part	left-panel/shared/list/by-you/row-2	12	340	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/shared/list/by-you/row-2/mark	20	355	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-2/text	44	344	192	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view
part	left-panel/shared/list/by-you/row-2/text/detail	44	364	192	18	-	share=grows	on elm ¶ Idle
part	left-panel/shared/list/by-you/row-3	12	390	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/shared/list/by-you/row-3/mark	20	405	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-3/text	44	394	192	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos
part	left-panel/shared/list/by-you/row-3/text/detail	44	414	192	18	-	share=grows	on willow ¶ Offline
frame	left-panel	1	Preferred	256x800	-	doorsWaiting=Open,Machines;open=Projects	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	232	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	40	32	-	-	-
part	left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	left-panel/header/doors/shared	124	12	40	32	-	-	-
part	left-panel/header/doors/projects	164	12	40	32	-	-	-
part	left-panel/header/doors/machines	204	12	40	32	-	-	-
part	left-panel/projects	12	56	232	732	GroupRelated	share=grows	-
part	left-panel/projects/above	12	56	232	32	GroupRelated	height=fixed	-
part	left-panel/projects/above/search	12	56	188	32	-	share=grows	Search
part	left-panel/projects/above/tools	212	56	32	32	Toolbar	share=fixed	-
part	left-panel/projects/list	12	100	232	688	GroupRelated	floorHeight=project-line;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/projects/list/praetorium	12	100	232	362	RowList	-	-
part	left-panel/projects/list/praetorium/project-line	12	100	232	32	-	share=grows	Praetorium ¶ 14
part	left-panel/projects/list/praetorium/start	12	136	232	64	Toolbar	share=grows;structure=wrap	New conversation ¶ Terminal
part	left-panel/projects/list/praetorium/row-1	12	204	232	46	DenseRow	ownRoot=true;stage=2	-
part	left-panel/projects/list/praetorium/row-1/mark	20	219	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-1/text	44	208	192	38	-	floor=label;grows=true;share=shrinks	Settings page stages
part	left-panel/projects/list/praetorium/row-1/text/detail	44	228	192	18	-	share=grows	settings · Claude · on pine ¶ 12 min
part	left-panel/projects/list/praetorium/row-2	12	254	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/projects/list/praetorium/row-2/mark	20	279	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-2/text	44	258	192	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes
part	left-panel/projects/list/praetorium/row-2/text/detail	44	298	192	18	-	share=grows	main · Codex · on pine ¶ 1 d
part	left-panel/projects/list/praetorium/row-3	12	324	232	66	DenseRow	ownRoot=true;stage=2	-
part	left-panel/projects/list/praetorium/row-3/mark	20	349	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-3/text	44	328	192	58	-	floor=label;grows=true;share=shrinks	Machines tab: what Specula says
part	left-panel/projects/list/praetorium/row-3/text/detail	44	368	192	18	-	share=grows	main · Claude · on elm ¶ 6 d
part	left-panel/projects/list/praetorium/disclosure-line-1	12	394	232	32	-	-	11
part	left-panel/projects/list/praetorium/disclosure-line-1/label	44	400	143	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Earlier conversations
part	left-panel/projects/list/praetorium/disclosure-line-2	12	430	232	32	-	-	4
part	left-panel/projects/list/praetorium/disclosure-line-2/label	44	436	151	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Worktrees
part	left-panel/projects/list/project-line-1	12	474	232	32	-	share=grows	household-kit ¶ 6
part	left-panel/projects/list/project-line-2	12	518	232	32	-	share=grows	Atlas ¶ 23
part	left-panel/projects/list/project-line-3	12	562	232	32	-	share=grows	household-ui ¶ 9
part	left-panel/projects/list/project-line-4	12	606	232	32	-	share=grows	Cerea ¶ 5
part	left-panel/projects/list/project-line-5	12	650	232	32	-	share=grows	tides ¶ 4
part	left-panel/projects/list/project-line-6	12	694	232	32	-	share=grows	desktop-files ¶ 3
part	left-panel/projects/list/project-line-7	12	738	232	32	-	share=grows	Pots ¶ 2
frame	left-panel	1	Preferred	256x800	-	doorsWaiting=Open,Machines;open=Machines	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	232	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	40	32	-	-	-
part	left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	left-panel/header/doors/shared	124	12	40	32	-	-	-
part	left-panel/header/doors/projects	164	12	40	32	-	-	-
part	left-panel/header/doors/machines	204	12	40	32	-	-	-
part	left-panel/machines	12	56	232	732	GroupRelated	height=ranges;overflow=scrolls;share=grows	-
part	left-panel/machines/list	12	56	232	404	GroupSeparate	-	-
part	left-panel/machines/list/online	12	56	232	234	RowList	-	-
part	left-panel/machines/list/online/small-heading	12	56	232	18	-	share=grows	Online
part	left-panel/machines/list/online/row-1	12	78	232	56	DenseRow	ownRoot=true;stage=2	CPU 12% · Memory 48% ¶ disk 61%
part	left-panel/machines/list/online/row-1/label	44	78	160	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	pine, this machine
part	left-panel/machines/list/online/row-1/actions	212	90	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/online/row-2	12	138	232	56	DenseRow	ownRoot=true;stage=2	CPU 97% · Memory 53% ¶ 2 CI jobs
part	left-panel/machines/list/online/row-2/label	44	138	160	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	left-panel/machines/list/online/row-2/actions	212	150	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/online/warning-line	12	198	232	32	-	share=grows	Backup is 26 hours old
part	left-panel/machines/list/online/row-3	12	234	232	56	DenseRow	ownRoot=true;stage=2	CPU 4% · Memory 31% ¶ disk 40%
part	left-panel/machines/list/online/row-3/label	44	234	160	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	cedar
part	left-panel/machines/list/online/row-3/actions	212	246	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/offline	12	314	232	90	RowList	-	-
part	left-panel/machines/list/offline/small-heading	12	314	232	18	-	share=grows	Offline
part	left-panel/machines/list/offline/row-1	12	336	232	32	DenseRow	ownRoot=true;stage=1	3 h ago
part	left-panel/machines/list/offline/row-1/label	44	342	143	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	willow
part	left-panel/machines/list/offline/row-2	12	372	232	32	DenseRow	ownRoot=true;stage=1	2 d ago
part	left-panel/machines/list/offline/row-2/label	44	378	143	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	d59500
part	left-panel/machines/list/specula	12	428	232	32	Toolbar	share=grows	Open Specula
frame	left-panel	1	Preferred	386x260	-	doorsWaiting=Open,Machines;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/open	12	70	362	178	GroupRelated	share=grows	-
part	left-panel/open/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	70	286	32	-	share=grows	New session
part	left-panel/open/above/tools	310	70	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	114	362	134	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/list/tabs	12	114	362	278	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	114	362	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	136	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-1/mark	20	178	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	140	250	92	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Claude · pine · household-kit · ~/Code/household-kit · feat/layout ¶ Reading the six row builders; the title floor is the label floor, so the row has two stages at the panel's widths. Drawing the component set next.
part	left-panel/open/list/tabs/row-1/trailing	302	170	64	32	-	share=fixed	Working
part	left-panel/open/list/tabs/row-2	12	240	362	102	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	244	250	94	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ Codex · pine · cosmic-term · ~/Code/cosmic-term · main ¶ I would like to run cargo test -p household-widgets --features content. May I?
part	left-panel/open/list/tabs/row-2/trailing	302	275	64	32	-	share=fixed	Approval
part	left-panel/open/list/tabs/row-3	12	346	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-3/mark	20	361	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	350	250	38	-	floor=label;grows=true;share=shrinks	zsh ¶ Terminal · pine · ~/Code
part	left-panel/open/list/tabs/row-3/trailing	302	353	64	32	-	share=fixed	Idle
part	left-panel/open/list/running	12	416	362	418	RowList	-	-
part	left-panel/open/list/running/small-heading	12	416	362	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	438	362	120	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-1/mark	20	490	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	442	250	112	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ Claude · elm · atlas · ~/Code/atlas · chapter ¶ The second chapter now reads well without the long aside. I rewrote section 4.3 to match it and the build is clean; the remaining question is whether the map in 4.5 is needed.
part	left-panel/open/list/running/row-1/trailing	302	482	64	32	-	share=fixed	Finished
part	left-panel/open/list/running/row-2	12	562	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-2/mark	20	604	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	566	250	92	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Codex · willow · ~/Pots ¶ Which of the three photographs should be the front view? The handle hides the rim in the second.
part	left-panel/open/list/running/row-2/trailing	302	596	64	32	-	share=fixed	Waiting
part	left-panel/open/list/running/row-3	12	666	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-3/mark	20	699	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	670	250	74	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Claude · pine · desktop-files · ~/desktop-files · main ¶ Checking the timer's last three runs against the log.
part	left-panel/open/list/running/row-3/trailing	302	691	64	32	-	share=fixed	Working
part	left-panel/open/list/running/row-4	12	752	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-4/mark	20	785	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	756	250	74	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ Claude · elm · tides · ~/Code/tides · week ¶ The week view now takes its days from the plan; nothing is waiting on me.
part	left-panel/open/list/running/row-4/trailing	302	777	64	32	-	share=fixed	Idle
part	left-panel/open/list/unavailable	12	858	362	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	858	362	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	880	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/unavailable/row-1/mark	20	895	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	884	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ Codex · elm · ~/Documents/Atlas
part	left-panel/open/list/unavailable/row-1/trailing	302	887	64	32	-	share=fixed	History
frame	left-panel	2	Preferred	386x260	-	doorsWaiting=Shared;open=Shared;waiting=1	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/shared	12	70	362	178	GroupRelated	height=ranges;overflow=scrolls;share=grows	-
part	left-panel/shared/request-card	12	70	362	114	Card	height=fixed	-
part	left-panel/shared/request-card/parts	28	86	330	82	GroupRelated	-	-
part	left-panel/shared/request-card/parts/who	28	86	330	38	-	height=fixed	Sam asks to take it over, on cedar ¶ 2 min
part	left-panel/shared/request-card/parts/who/label	60	86	258	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Tide app: the week view
part	left-panel/shared/request-card/parts/answers	28	136	330	32	-	height=fixed;share=grows;structure=wrap	Accept ¶ Decline
part	left-panel/shared/list	12	196	362	380	GroupSeparate	-	-
part	left-panel/shared/list/with-you	12	196	362	188	RowList	-	-
part	left-panel/shared/list/with-you/small-heading	12	196	362	18	-	share=grows	Shared with you
part	left-panel/shared/list/with-you/row-1	12	218	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-1/mark	20	233	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-1/text	44	222	250	38	-	floor=label;grows=true;share=shrinks	Parser for the hub catalogue ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-1/trailing	302	225	64	32	-	share=fixed	Working
part	left-panel/shared/list/with-you/row-2	12	268	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-2/text	44	272	250	38	-	floor=label;grows=true;share=shrinks	Train schedule for January ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-2/trailing	302	275	64	32	-	share=fixed	Idle
part	left-panel/shared/list/with-you/row-3	12	318	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-3/mark	20	343	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-3/text	44	322	250	58	-	floor=label;grows=true;share=shrinks	Runner images for the household apps ¶ Sam · elm
part	left-panel/shared/list/with-you/row-3/trailing	302	335	64	32	-	share=fixed	Offline
part	left-panel/shared/list/by-you	12	408	362	168	RowList	-	-
part	left-panel/shared/list/by-you/small-heading	12	408	362	18	-	share=grows	Shared by you
part	left-panel/shared/list/by-you/row-1	12	430	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-1/mark	20	445	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-1/text	44	434	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ on pine
part	left-panel/shared/list/by-you/row-1/trailing	302	437	64	32	-	share=fixed	Working
part	left-panel/shared/list/by-you/row-2	12	480	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-2/mark	20	495	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-2/text	44	484	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ on elm
part	left-panel/shared/list/by-you/row-2/trailing	302	487	64	32	-	share=fixed	Idle
part	left-panel/shared/list/by-you/row-3	12	530	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-3/mark	20	545	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-3/text	44	534	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ on willow
part	left-panel/shared/list/by-you/row-3/trailing	302	537	64	32	-	share=fixed	Offline
frame	left-panel	2	Preferred	386x200	-	doorsWaiting=Open,Machines;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/open	12	70	362	118	GroupRelated	height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	70	286	32	-	share=grows	New session
part	left-panel/open/above/tools	310	70	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	114	362	812	GroupSeparate	-	-
part	left-panel/open/list/tabs	12	114	362	278	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	114	362	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	136	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-1/mark	20	178	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	140	250	92	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Claude · pine · household-kit · ~/Code/household-kit · feat/layout ¶ Reading the six row builders; the title floor is the label floor, so the row has two stages at the panel's widths. Drawing the component set next.
part	left-panel/open/list/tabs/row-1/trailing	302	170	64	32	-	share=fixed	Working
part	left-panel/open/list/tabs/row-2	12	240	362	102	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	244	250	94	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ Codex · pine · cosmic-term · ~/Code/cosmic-term · main ¶ I would like to run cargo test -p household-widgets --features content. May I?
part	left-panel/open/list/tabs/row-2/trailing	302	275	64	32	-	share=fixed	Approval
part	left-panel/open/list/tabs/row-3	12	346	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-3/mark	20	361	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	350	250	38	-	floor=label;grows=true;share=shrinks	zsh ¶ Terminal · pine · ~/Code
part	left-panel/open/list/tabs/row-3/trailing	302	353	64	32	-	share=fixed	Idle
part	left-panel/open/list/running	12	416	362	418	RowList	-	-
part	left-panel/open/list/running/small-heading	12	416	362	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	438	362	120	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-1/mark	20	490	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	442	250	112	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ Claude · elm · atlas · ~/Code/atlas · chapter ¶ The second chapter now reads well without the long aside. I rewrote section 4.3 to match it and the build is clean; the remaining question is whether the map in 4.5 is needed.
part	left-panel/open/list/running/row-1/trailing	302	482	64	32	-	share=fixed	Finished
part	left-panel/open/list/running/row-2	12	562	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-2/mark	20	604	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	566	250	92	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Codex · willow · ~/Pots ¶ Which of the three photographs should be the front view? The handle hides the rim in the second.
part	left-panel/open/list/running/row-2/trailing	302	596	64	32	-	share=fixed	Waiting
part	left-panel/open/list/running/row-3	12	666	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-3/mark	20	699	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	670	250	74	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Claude · pine · desktop-files · ~/desktop-files · main ¶ Checking the timer's last three runs against the log.
part	left-panel/open/list/running/row-3/trailing	302	691	64	32	-	share=fixed	Working
part	left-panel/open/list/running/row-4	12	752	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-4/mark	20	785	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	756	250	74	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ Claude · elm · tides · ~/Code/tides · week ¶ The week view now takes its days from the plan; nothing is waiting on me.
part	left-panel/open/list/running/row-4/trailing	302	777	64	32	-	share=fixed	Idle
part	left-panel/open/list/unavailable	12	858	362	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	858	362	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	880	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/unavailable/row-1/mark	20	895	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	884	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ Codex · elm · ~/Documents/Atlas
part	left-panel/open/list/unavailable/row-1/trailing	302	887	64	32	-	share=fixed	History
frame	left-panel	2	Preferred	386x200	-	doorsWaiting=Open,Machines;open=Conversations	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/conversations	12	70	362	118	GroupRelated	height=ranges;overflow=scrolls;share=grows	-
part	left-panel/conversations/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/conversations/above/search	12	70	318	32	-	share=grows	Search
part	left-panel/conversations/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/conversations/list	12	114	362	782	GroupSeparate	-	-
part	left-panel/conversations/list/pinned	12	114	362	208	RowList	-	-
part	left-panel/conversations/list/pinned/small-heading	12	114	362	18	-	share=grows	Pinned
part	left-panel/conversations/list/pinned/row-1	12	136	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/pinned/row-1/mark	20	161	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-1/text	44	140	250	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	left-panel/conversations/list/pinned/row-1/trailing	302	153	64	32	-	share=fixed	2 h
part	left-panel/conversations/list/pinned/row-2	12	206	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/pinned/row-2/mark	20	221	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-2/text	44	210	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ ~/Code/household-kit · Claude · tests pass
part	left-panel/conversations/list/pinned/row-2/trailing	302	213	64	32	-	share=fixed	5 min
part	left-panel/conversations/list/pinned/row-2/trailing/controls	302	213	64	32	-	-	-
part	left-panel/conversations/list/pinned/row-2/trailing/controls/pin	302	213	32	32	-	-	-
part	left-panel/conversations/list/pinned/row-2/trailing/controls/archive	334	213	32	32	-	-	-
part	left-panel/conversations/list/pinned/row-3	12	256	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/pinned/row-3/mark	20	281	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/pinned/row-3/text	44	260	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ ~/Code/cosmic-term · Codex · on pine
part	left-panel/conversations/list/pinned/row-3/trailing	302	273	64	32	-	share=fixed	1 d
part	left-panel/conversations/list/recent	12	346	362	494	RowList	-	-
part	left-panel/conversations/list/recent/small-heading	12	346	362	18	-	share=grows	Recent
part	left-panel/conversations/list/recent/row-1	12	368	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-1/mark	20	383	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-1/text	44	372	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ ~/Code/cosmic-term · Claude
part	left-panel/conversations/list/recent/row-1/trailing	302	375	64	32	-	share=fixed	12 min
part	left-panel/conversations/list/recent/row-2	12	418	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-2/mark	20	443	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-2/text	44	422	250	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm
part	left-panel/conversations/list/recent/row-2/trailing	302	435	64	32	-	share=fixed	40 min
part	left-panel/conversations/list/recent/row-3	12	488	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-3/mark	20	503	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-3/text	44	492	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ ~/Pots · Codex · on willow
part	left-panel/conversations/list/recent/row-3/trailing	302	495	64	32	-	share=fixed	3 h
part	left-panel/conversations/list/recent/row-4	12	538	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-4/mark	20	553	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-4/text	44	542	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ ~/Code/tides · Claude · on elm
part	left-panel/conversations/list/recent/row-4/trailing	302	545	64	32	-	share=fixed	5 h
part	left-panel/conversations/list/recent/row-5	12	588	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-5/mark	20	603	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-5/text	44	592	250	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ ~/desktop-files · Claude · on pine
part	left-panel/conversations/list/recent/row-5/trailing	302	595	64	32	-	share=fixed	1 d
part	left-panel/conversations/list/recent/row-6	12	638	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-6/mark	20	663	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-6/text	44	642	250	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots ¶ ~/Code/household-ui · Claude
part	left-panel/conversations/list/recent/row-6/trailing	302	655	64	32	-	share=fixed	2 d
part	left-panel/conversations/list/recent/row-7	12	708	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-7/mark	20	723	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-7/text	44	712	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm
part	left-panel/conversations/list/recent/row-7/trailing	302	715	64	32	-	share=fixed	3 d
part	left-panel/conversations/list/recent/row-8	12	758	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/recent/row-8/mark	20	773	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/recent/row-8/text	44	762	250	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow ¶ ~/Code/household-kit · Claude
part	left-panel/conversations/list/recent/row-8/trailing	302	765	64	32	-	share=fixed	4 d
part	left-panel/conversations/list/recent/more	12	808	362	32	Toolbar	share=grows	Show 20 more
part	left-panel/conversations/list/disclosure-line	12	864	362	32	-	-	2
part	left-panel/conversations/list/disclosure-line/label	44	870	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
frame	left-panel	1	Preferred	386x480	-	doorsWaiting=Shared;open=Shared;waiting=1	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/shared	12	70	362	398	GroupRelated	share=grows	-
part	left-panel/shared/request-card	12	70	362	114	Card	height=fixed	-
part	left-panel/shared/request-card/parts	28	86	330	82	GroupRelated	-	-
part	left-panel/shared/request-card/parts/who	28	86	330	38	-	height=fixed	Sam asks to take it over, on cedar ¶ 2 min
part	left-panel/shared/request-card/parts/who/label	60	86	258	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Tide app: the week view
part	left-panel/shared/request-card/parts/answers	28	136	330	32	-	height=fixed;share=grows;structure=wrap	Accept ¶ Decline
part	left-panel/shared/list	12	196	362	272	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/shared/list/with-you	12	196	362	188	RowList	-	-
part	left-panel/shared/list/with-you/small-heading	12	196	362	18	-	share=grows	Shared with you
part	left-panel/shared/list/with-you/row-1	12	218	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-1/mark	20	233	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-1/text	44	222	250	38	-	floor=label;grows=true;share=shrinks	Parser for the hub catalogue ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-1/trailing	302	225	64	32	-	share=fixed	Working
part	left-panel/shared/list/with-you/row-2	12	268	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-2/text	44	272	250	38	-	floor=label;grows=true;share=shrinks	Train schedule for January ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-2/trailing	302	275	64	32	-	share=fixed	Idle
part	left-panel/shared/list/with-you/row-3	12	318	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-3/mark	20	343	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-3/text	44	322	250	58	-	floor=label;grows=true;share=shrinks	Runner images for the household apps ¶ Sam · elm
part	left-panel/shared/list/with-you/row-3/trailing	302	335	64	32	-	share=fixed	Offline
part	left-panel/shared/list/by-you	12	408	362	168	RowList	-	-
part	left-panel/shared/list/by-you/small-heading	12	408	362	18	-	share=grows	Shared by you
part	left-panel/shared/list/by-you/row-1	12	430	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-1/mark	20	445	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-1/text	44	434	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ on pine
part	left-panel/shared/list/by-you/row-1/trailing	302	437	64	32	-	share=fixed	Working
part	left-panel/shared/list/by-you/row-2	12	480	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-2/mark	20	495	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-2/text	44	484	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ on elm
part	left-panel/shared/list/by-you/row-2/trailing	302	487	64	32	-	share=fixed	Idle
part	left-panel/shared/list/by-you/row-3	12	530	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-3/mark	20	545	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-3/text	44	534	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ on willow
part	left-panel/shared/list/by-you/row-3/trailing	302	537	64	32	-	share=fixed	Offline
frame	left-panel	1	Preferred	386x480	-	doorsWaiting=Open,Machines;open=Conversations;typed=copper	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/conversations	12	70	362	398	GroupRelated	share=grows	-
part	left-panel/conversations/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/conversations/above/search	12	70	318	32	-	share=grows	copper
part	left-panel/conversations/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/conversations/list	12	114	362	354	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/conversations/list/titles	12	114	362	138	RowList	-	-
part	left-panel/conversations/list/titles/small-heading	12	114	362	18	-	share=grows	In titles ¶ 2
part	left-panel/conversations/list/titles/row-1	12	136	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/titles/row-1/mark	20	161	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/titles/row-1/text	44	140	250	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	left-panel/conversations/list/titles/row-1/trailing	302	153	64	32	-	share=fixed	2 h
part	left-panel/conversations/list/titles/row-2	12	206	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/titles/row-2/mark	20	221	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/titles/row-2/text	44	210	250	38	-	floor=label;grows=true;share=shrinks	Copper plates: notes for the talk ¶ ~/Documents/Atlas · Claude
part	left-panel/conversations/list/titles/row-2/trailing	302	213	64	32	-	share=fixed	Nov
part	left-panel/conversations/list/text	12	276	362	368	RowList	-	-
part	left-panel/conversations/list/text/small-heading	12	276	362	18	-	share=grows	In the text ¶ 3
part	left-panel/conversations/list/text/row-1	12	298	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/text/row-1/mark	20	340	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/text/row-1/text	44	302	250	92	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm ¶ … the same method as for the copper plate of the northern coast, so the tool appears only once …
part	left-panel/conversations/list/text/row-1/trailing	302	332	64	32	-	share=fixed	3 d
part	left-panel/conversations/list/text/row-2	12	402	362	120	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/text/row-2/mark	20	454	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/text/row-2/text	44	406	250	112	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm ¶ … take the copper plate on those two shelves and count the finished sheets of paper size …
part	left-panel/conversations/list/text/row-2/trailing	302	446	64	32	-	share=fixed	40 min
part	left-panel/conversations/list/text/row-3	12	526	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/conversations/list/text/row-3/mark	20	559	16	16	-	share=fixed;width=16	-
part	left-panel/conversations/list/text/row-3/text	44	530	250	74	-	floor=label;grows=true;share=shrinks	August garden plans ¶ ~/Documents/Atlas · Claude ¶ … every copper plate in the table was made with the same tool …
part	left-panel/conversations/list/text/row-3/trailing	302	551	64	32	-	share=fixed	Aug
part	left-panel/conversations/list/text/more	12	612	362	32	Toolbar	share=grows	Search further
frame	left-panel	1	Preferred	386x480	-	open=Machines;specula=false	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/machines	12	70	362	398	GroupRelated	height=ranges;overflow=scrolls;share=grows	-
part	left-panel/machines/warning-line	12	70	362	32	-	share=grows	No status: Specula is not running
part	left-panel/machines/list	12	114	362	176	GroupSeparate	-	-
part	left-panel/machines/list/all	12	114	362	176	RowList	-	-
part	left-panel/machines/list/all/row-1	12	114	362	32	DenseRow	ownRoot=true;stage=1	-
part	left-panel/machines/list/all/row-1/label	44	120	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	pine, this machine
part	left-panel/machines/list/all/row-1/actions	342	114	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/all/row-2	12	150	362	32	DenseRow	ownRoot=true;stage=1	-
part	left-panel/machines/list/all/row-2/label	44	156	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	elm
part	left-panel/machines/list/all/row-2/actions	342	150	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/all/row-3	12	186	362	32	DenseRow	ownRoot=true;stage=1	-
part	left-panel/machines/list/all/row-3/label	44	192	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	cedar
part	left-panel/machines/list/all/row-3/actions	342	186	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/all/row-4	12	222	362	32	DenseRow	ownRoot=true;stage=1	-
part	left-panel/machines/list/all/row-4/label	44	228	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	willow
part	left-panel/machines/list/all/row-4/actions	342	222	32	32	Toolbar	share=fixed	-
part	left-panel/machines/list/all/row-5	12	258	362	32	DenseRow	ownRoot=true;stage=1	-
part	left-panel/machines/list/all/row-5/label	44	264	290	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	d59500
part	left-panel/machines/list/all/row-5/actions	342	258	32	32	Toolbar	share=fixed	-
frame	left-panel	1	Preferred	386x480	-	doorsWaiting=Open,Machines;menu=Open;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/open	12	70	362	398	GroupRelated	share=grows	-
part	left-panel/open/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	70	286	32	-	share=grows	New session
part	left-panel/open/above/tools	310	70	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	114	362	354	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/list/tabs	12	114	362	278	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	114	362	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	136	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-1/mark	20	178	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	140	250	92	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Claude · pine · household-kit · ~/Code/household-kit · feat/layout ¶ Reading the six row builders; the title floor is the label floor, so the row has two stages at the panel's widths. Drawing the component set next.
part	left-panel/open/list/tabs/row-1/trailing	302	170	64	32	-	share=fixed	Working
part	left-panel/open/list/tabs/row-2	12	240	362	102	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	244	250	94	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ Codex · pine · cosmic-term · ~/Code/cosmic-term · main ¶ I would like to run cargo test -p household-widgets --features content. May I?
part	left-panel/open/list/tabs/row-2/trailing	302	275	64	32	-	share=fixed	Approval
part	left-panel/open/list/tabs/row-3	12	346	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-3/mark	20	361	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	350	250	38	-	floor=label;grows=true;share=shrinks	zsh ¶ Terminal · pine · ~/Code
part	left-panel/open/list/tabs/row-3/trailing	302	353	64	32	-	share=fixed	Idle
part	left-panel/open/list/running	12	416	362	418	RowList	-	-
part	left-panel/open/list/running/small-heading	12	416	362	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	438	362	120	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-1/mark	20	490	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	442	250	112	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ Claude · elm · atlas · ~/Code/atlas · chapter ¶ The second chapter now reads well without the long aside. I rewrote section 4.3 to match it and the build is clean; the remaining question is whether the map in 4.5 is needed.
part	left-panel/open/list/running/row-1/trailing	302	482	64	32	-	share=fixed	Finished
part	left-panel/open/list/running/row-2	12	562	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-2/mark	20	604	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	566	250	92	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Codex · willow · ~/Pots ¶ Which of the three photographs should be the front view? The handle hides the rim in the second.
part	left-panel/open/list/running/row-2/trailing	302	596	64	32	-	share=fixed	Waiting
part	left-panel/open/list/running/row-3	12	666	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-3/mark	20	699	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	670	250	74	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Claude · pine · desktop-files · ~/desktop-files · main ¶ Checking the timer's last three runs against the log.
part	left-panel/open/list/running/row-3/trailing	302	691	64	32	-	share=fixed	Working
part	left-panel/open/list/running/row-4	12	752	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-4/mark	20	785	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	756	250	74	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ Claude · elm · tides · ~/Code/tides · week ¶ The week view now takes its days from the plan; nothing is waiting on me.
part	left-panel/open/list/running/row-4/trailing	302	777	64	32	-	share=fixed	Idle
part	left-panel/open/list/unavailable	12	858	362	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	858	362	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	880	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/unavailable/row-1/mark	20	895	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	884	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ Codex · elm · ~/Documents/Atlas
part	left-panel/open/list/unavailable/row-1/trailing	302	887	64	32	-	share=fixed	History
part	left-panel/menu	154	102	220	80	-	align=end;attached=below;to=button	Search these sessions… ¶ One line per session
frame	left-panel	1	Preferred	386x480	-	doorsWaiting=Open,Machines;menu=Projects;open=Projects	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/projects	12	70	362	398	GroupRelated	share=grows	-
part	left-panel/projects/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/projects/above/search	12	70	318	32	-	share=grows	Search
part	left-panel/projects/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/projects/list	12	114	362	354	GroupRelated	floorHeight=project-line;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/projects/list/praetorium	12	114	362	310	RowList	-	-
part	left-panel/projects/list/praetorium/project-line	12	114	362	32	-	share=grows	Praetorium ¶ 14
part	left-panel/projects/list/praetorium/start	12	150	362	32	Toolbar	share=grows;structure=wrap	New conversation ¶ Terminal
part	left-panel/projects/list/praetorium/row-1	12	186	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-1/mark	20	201	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-1/text	44	190	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ settings · Claude · on pine
part	left-panel/projects/list/praetorium/row-1/trailing	302	193	64	32	-	share=fixed	12 min
part	left-panel/projects/list/praetorium/row-2	12	236	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-2/mark	20	261	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-2/text	44	240	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ main · Codex · on pine
part	left-panel/projects/list/praetorium/row-2/trailing	302	253	64	32	-	share=fixed	1 d
part	left-panel/projects/list/praetorium/row-3	12	306	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-3/mark	20	321	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-3/text	44	310	250	38	-	floor=label;grows=true;share=shrinks	Machines tab: what Specula says ¶ main · Claude · on elm
part	left-panel/projects/list/praetorium/row-3/trailing	302	313	64	32	-	share=fixed	6 d
part	left-panel/projects/list/praetorium/disclosure-line-1	12	356	362	32	-	-	11
part	left-panel/projects/list/praetorium/disclosure-line-1/label	44	362	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Earlier conversations
part	left-panel/projects/list/praetorium/disclosure-line-2	12	392	362	32	-	-	4
part	left-panel/projects/list/praetorium/disclosure-line-2/label	44	398	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Worktrees
part	left-panel/projects/list/project-line-1	12	436	362	32	-	share=grows	household-kit ¶ 6
part	left-panel/projects/list/project-line-2	12	480	362	32	-	share=grows	Atlas ¶ 23
part	left-panel/projects/list/project-line-3	12	524	362	32	-	share=grows	household-ui ¶ 9
part	left-panel/projects/list/project-line-4	12	568	362	32	-	share=grows	Cerea ¶ 5
part	left-panel/projects/list/project-line-5	12	612	362	32	-	share=grows	tides ¶ 4
part	left-panel/projects/list/project-line-6	12	656	362	32	-	share=grows	desktop-files ¶ 3
part	left-panel/projects/list/project-line-7	12	700	362	32	-	share=grows	Pots ¶ 2
part	left-panel/menu	118	102	256	262	-	align=end;attached=below;to=button	Add project… ¶ Add from another machine ¶ All ¶ Mine ¶ Others ¶ Local ¶ Pinned projects only
frame	left-panel	1	Preferred	386x360	-	empty=true;open=Projects	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/projects	12	70	362	278	GroupRelated	share=grows	-
part	left-panel/projects/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/projects/above/search	12	70	318	32	-	share=grows	Search
part	left-panel/projects/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/projects/nothing	12	114	362	234	GroupRelated	share=grows	-
part	left-panel/projects/nothing/nothing-yet	12	174	362	114	-	share=grows	No projects yet ¶ Add a folder with a repository, on this machine or another.
frame	left-panel	1	Preferred	386x360	-	empty=true;open=Shared	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/shared	12	70	362	278	GroupRelated	share=grows	-
part	left-panel/shared/nothing	12	70	362	278	GroupRelated	share=grows	-
part	left-panel/shared/nothing/nothing-yet	12	152	362	114	-	share=grows	Nothing shared ¶ Conversations others share with you show here, and those you share from a conversation's menu.
frame	left-panel	1	Preferred	386x360	-	doorsWaiting=Open,Machines;headerBar=hidden;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/open	12	70	362	234	GroupRelated	share=grows	-
part	left-panel/open/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	70	286	32	-	share=grows	New session
part	left-panel/open/above/tools	310	70	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	114	362	190	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/list/tabs	12	114	362	278	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	114	362	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	136	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-1/mark	20	178	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	140	250	92	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Claude · pine · household-kit · ~/Code/household-kit · feat/layout ¶ Reading the six row builders; the title floor is the label floor, so the row has two stages at the panel's widths. Drawing the component set next.
part	left-panel/open/list/tabs/row-1/trailing	302	170	64	32	-	share=fixed	Working
part	left-panel/open/list/tabs/row-2	12	240	362	102	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-2/mark	20	283	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	244	250	94	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ Codex · pine · cosmic-term · ~/Code/cosmic-term · main ¶ I would like to run cargo test -p household-widgets --features content. May I?
part	left-panel/open/list/tabs/row-2/trailing	302	275	64	32	-	share=fixed	Approval
part	left-panel/open/list/tabs/row-3	12	346	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-3/mark	20	361	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	350	250	38	-	floor=label;grows=true;share=shrinks	zsh ¶ Terminal · pine · ~/Code
part	left-panel/open/list/tabs/row-3/trailing	302	353	64	32	-	share=fixed	Idle
part	left-panel/open/list/running	12	416	362	418	RowList	-	-
part	left-panel/open/list/running/small-heading	12	416	362	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	438	362	120	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-1/mark	20	490	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	442	250	112	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ Claude · elm · atlas · ~/Code/atlas · chapter ¶ The second chapter now reads well without the long aside. I rewrote section 4.3 to match it and the build is clean; the remaining question is whether the map in 4.5 is needed.
part	left-panel/open/list/running/row-1/trailing	302	482	64	32	-	share=fixed	Finished
part	left-panel/open/list/running/row-2	12	562	362	100	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-2/mark	20	604	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	566	250	92	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Codex · willow · ~/Pots ¶ Which of the three photographs should be the front view? The handle hides the rim in the second.
part	left-panel/open/list/running/row-2/trailing	302	596	64	32	-	share=fixed	Waiting
part	left-panel/open/list/running/row-3	12	666	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-3/mark	20	699	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	670	250	74	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Claude · pine · desktop-files · ~/desktop-files · main ¶ Checking the timer's last three runs against the log.
part	left-panel/open/list/running/row-3/trailing	302	691	64	32	-	share=fixed	Working
part	left-panel/open/list/running/row-4	12	752	362	82	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-4/mark	20	785	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	756	250	74	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ Claude · elm · tides · ~/Code/tides · week ¶ The week view now takes its days from the plan; nothing is waiting on me.
part	left-panel/open/list/running/row-4/trailing	302	777	64	32	-	share=fixed	Idle
part	left-panel/open/list/unavailable	12	858	362	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	858	362	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	880	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/unavailable/row-1/mark	20	895	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	884	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ Codex · elm · ~/Documents/Atlas
part	left-panel/open/list/unavailable/row-1/trailing	302	887	64	32	-	share=fixed	History
part	left-panel/disclosure-line	12	316	362	32	-	-	 
part	left-panel/disclosure-line/label	44	322	289	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Menu
frame	left-panel	1	Preferred	386x360	-	doorsWaiting=Open,Machines;messages=false;open=Open	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/open	12	70	362	278	GroupRelated	share=grows	-
part	left-panel/open/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/open/above/new	12	70	286	32	-	share=grows	New session
part	left-panel/open/above/tools	310	70	64	32	Toolbar	share=fixed	-
part	left-panel/open/list	12	114	362	234	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/open/list/tabs	12	114	362	188	RowList	-	-
part	left-panel/open/list/tabs/small-heading	12	114	362	18	-	share=grows	Tabs
part	left-panel/open/list/tabs/row-1	12	136	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-1/mark	20	151	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-1/text	44	140	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ Claude · pine · household-kit · ~/Code/household-kit · feat/layout
part	left-panel/open/list/tabs/row-1/trailing	302	143	64	32	-	share=fixed	Working
part	left-panel/open/list/tabs/row-2	12	186	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-2/mark	20	211	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-2/text	44	190	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ Codex · pine · cosmic-term · ~/Code/cosmic-term · main
part	left-panel/open/list/tabs/row-2/trailing	302	203	64	32	-	share=fixed	Approval
part	left-panel/open/list/tabs/row-3	12	256	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/tabs/row-3/mark	20	271	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/tabs/row-3/text	44	260	250	38	-	floor=label;grows=true;share=shrinks	zsh ¶ Terminal · pine · ~/Code
part	left-panel/open/list/tabs/row-3/trailing	302	263	64	32	-	share=fixed	Idle
part	left-panel/open/list/running	12	326	362	238	RowList	-	-
part	left-panel/open/list/running/small-heading	12	326	362	18	-	share=grows	Running
part	left-panel/open/list/running/row-1	12	348	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-1/mark	20	373	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-1/text	44	352	250	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ Claude · elm · atlas · ~/Code/atlas · chapter
part	left-panel/open/list/running/row-1/trailing	302	365	64	32	-	share=fixed	Finished
part	left-panel/open/list/running/row-2	12	418	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-2/mark	20	433	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-2/text	44	422	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ Codex · willow · ~/Pots
part	left-panel/open/list/running/row-2/trailing	302	425	64	32	-	share=fixed	Waiting
part	left-panel/open/list/running/row-3	12	468	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-3/mark	20	483	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-3/text	44	472	250	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ Claude · pine · desktop-files · ~/desktop-files · main
part	left-panel/open/list/running/row-3/trailing	302	475	64	32	-	share=fixed	Working
part	left-panel/open/list/running/row-4	12	518	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/running/row-4/mark	20	533	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/running/row-4/text	44	522	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ Claude · elm · tides · ~/Code/tides · week
part	left-panel/open/list/running/row-4/trailing	302	525	64	32	-	share=fixed	Idle
part	left-panel/open/list/unavailable	12	588	362	68	RowList	-	-
part	left-panel/open/list/unavailable/small-heading	12	588	362	18	-	share=grows	Unavailable
part	left-panel/open/list/unavailable/row-1	12	610	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/open/list/unavailable/row-1/mark	20	625	16	16	-	share=fixed;width=16	-
part	left-panel/open/list/unavailable/row-1/text	44	614	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ Codex · elm · ~/Documents/Atlas
part	left-panel/open/list/unavailable/row-1/trailing	302	617	64	32	-	share=fixed	History
frame	left-panel	1	Preferred	386x480	-	doorsWaiting=Open,Machines;open=Shared	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/shared	12	70	362	398	GroupRelated	share=grows	-
part	left-panel/shared/list	12	70	362	398	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/shared/list/with-you	12	70	362	202	RowList	-	-
part	left-panel/shared/list/with-you/group-heading	12	70	362	32	-	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/group-heading/label	20	73	354	26	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Shared with you
part	left-panel/shared/list/with-you/row-1	12	106	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-1/mark	20	121	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-1/text	44	110	250	38	-	floor=label;grows=true;share=shrinks	Parser for the hub catalogue ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-1/trailing	302	113	64	32	-	share=fixed	Working
part	left-panel/shared/list/with-you/row-2	12	156	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-2/mark	20	171	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-2/text	44	160	250	38	-	floor=label;grows=true;share=shrinks	Train schedule for January ¶ Sam · cedar
part	left-panel/shared/list/with-you/row-2/trailing	302	163	64	32	-	share=fixed	Idle
part	left-panel/shared/list/with-you/row-3	12	206	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/with-you/row-3/mark	20	231	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/with-you/row-3/text	44	210	250	58	-	floor=label;grows=true;share=shrinks	Runner images for the household apps ¶ Sam · elm
part	left-panel/shared/list/with-you/row-3/trailing	302	223	64	32	-	share=fixed	Offline
part	left-panel/shared/list/by-you	12	296	362	182	RowList	-	-
part	left-panel/shared/list/by-you/group-heading	12	296	362	32	-	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/group-heading/label	20	299	354	26	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Shared by you
part	left-panel/shared/list/by-you/row-1	12	332	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-1/mark	20	347	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-1/text	44	336	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ on pine
part	left-panel/shared/list/by-you/row-1/trailing	302	339	64	32	-	share=fixed	Working
part	left-panel/shared/list/by-you/row-2	12	382	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-2/mark	20	397	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-2/text	44	386	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ on elm
part	left-panel/shared/list/by-you/row-2/trailing	302	389	64	32	-	share=fixed	Idle
part	left-panel/shared/list/by-you/row-3	12	432	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/shared/list/by-you/row-3/mark	20	447	16	16	-	share=fixed;width=16	-
part	left-panel/shared/list/by-you/row-3/text	44	436	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ on willow
part	left-panel/shared/list/by-you/row-3/trailing	302	439	64	32	-	share=fixed	Offline
frame	left-panel	1	Preferred	386x480	-	doorsWaiting=Open,Machines;open=Projects	Panel	floor=left-panel/header;share=shrinks	-
part	left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	left-panel/header/doors/open	44	12	47	46	-	-	Open
part	left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	left-panel/projects	12	70	362	398	GroupRelated	share=grows	-
part	left-panel/projects/above	12	70	362	32	GroupRelated	height=fixed	-
part	left-panel/projects/above/search	12	70	318	32	-	share=grows	Search
part	left-panel/projects/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	left-panel/projects/list	12	114	362	354	GroupRelated	floorHeight=project-line;height=ranges;overflow=scrolls;share=grows	-
part	left-panel/projects/list/praetorium	12	114	362	310	RowList	-	-
part	left-panel/projects/list/praetorium/disclosure-line-1	12	114	362	32	-	-	14
part	left-panel/projects/list/praetorium/disclosure-line-1/label	44	120	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Praetorium
part	left-panel/projects/list/praetorium/start	12	150	362	32	Toolbar	share=grows;structure=wrap	New conversation ¶ Terminal
part	left-panel/projects/list/praetorium/row-1	12	186	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-1/mark	20	201	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-1/text	44	190	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ settings · Claude · on pine
part	left-panel/projects/list/praetorium/row-1/trailing	302	193	64	32	-	share=fixed	12 min
part	left-panel/projects/list/praetorium/row-2	12	236	362	66	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-2/mark	20	261	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-2/text	44	240	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ main · Codex · on pine
part	left-panel/projects/list/praetorium/row-2/trailing	302	253	64	32	-	share=fixed	1 d
part	left-panel/projects/list/praetorium/row-3	12	306	362	46	DenseRow	ownRoot=true;stage=1	-
part	left-panel/projects/list/praetorium/row-3/mark	20	321	16	16	-	share=fixed;width=16	-
part	left-panel/projects/list/praetorium/row-3/text	44	310	250	38	-	floor=label;grows=true;share=shrinks	Machines tab: what Specula says ¶ main · Claude · on elm
part	left-panel/projects/list/praetorium/row-3/trailing	302	313	64	32	-	share=fixed	6 d
part	left-panel/projects/list/praetorium/disclosure-line-2	12	356	362	32	-	-	11
part	left-panel/projects/list/praetorium/disclosure-line-2/label	44	362	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Earlier conversations
part	left-panel/projects/list/praetorium/disclosure-line-3	12	392	362	32	-	-	4
part	left-panel/projects/list/praetorium/disclosure-line-3/label	44	398	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Worktrees
part	left-panel/projects/list/disclosure-line-1	12	436	362	32	-	-	6
part	left-panel/projects/list/disclosure-line-1/label	44	442	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	household-kit
part	left-panel/projects/list/disclosure-line-2	12	480	362	32	-	-	23
part	left-panel/projects/list/disclosure-line-2/label	44	486	273	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Atlas
part	left-panel/projects/list/disclosure-line-3	12	524	362	32	-	-	9
part	left-panel/projects/list/disclosure-line-3/label	44	530	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	household-ui
part	left-panel/projects/list/disclosure-line-4	12	568	362	32	-	-	5
part	left-panel/projects/list/disclosure-line-4/label	44	574	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Cerea
part	left-panel/projects/list/disclosure-line-5	12	612	362	32	-	-	4
part	left-panel/projects/list/disclosure-line-5/label	44	618	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	tides
part	left-panel/projects/list/disclosure-line-6	12	656	362	32	-	-	3
part	left-panel/projects/list/disclosure-line-6/label	44	662	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	desktop-files
part	left-panel/projects/list/disclosure-line-7	12	700	362	32	-	-	2
part	left-panel/projects/list/disclosure-line-7/label	44	706	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Pots
frame	window	1	Preferred	1100x800	-	open=Conversations	Split	-	-
part	window/left-panel	0	0	386	800	Panel	floor=left-panel/header;share=shrinks	-
part	window/left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	window/left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	window/left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	window/left-panel/header/doors/open	44	12	47	46	-	-	Open
part	window/left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	window/left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	window/left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	window/left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	window/left-panel/conversations	12	70	362	718	GroupRelated	share=grows	-
part	window/left-panel/conversations/above	12	70	362	32	GroupRelated	height=fixed	-
part	window/left-panel/conversations/above/search	12	70	318	32	-	share=grows	Search
part	window/left-panel/conversations/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	window/left-panel/conversations/list	12	114	362	674	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	window/left-panel/conversations/list/pinned	12	114	362	208	RowList	-	-
part	window/left-panel/conversations/list/pinned/small-heading	12	114	362	18	-	share=grows	Pinned
part	window/left-panel/conversations/list/pinned/row-1	12	136	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-1/mark	20	161	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-1/text	44	140	250	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	window/left-panel/conversations/list/pinned/row-1/trailing	302	153	64	32	-	share=fixed	2 h
part	window/left-panel/conversations/list/pinned/row-2	12	206	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-2/mark	20	221	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-2/text	44	210	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ ~/Code/household-kit · Claude · tests pass
part	window/left-panel/conversations/list/pinned/row-2/trailing	302	213	64	32	-	share=fixed	5 min
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls	302	213	64	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/pin	302	213	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/archive	334	213	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-3	12	256	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-3/mark	20	281	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-3/text	44	260	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ ~/Code/cosmic-term · Codex · on pine
part	window/left-panel/conversations/list/pinned/row-3/trailing	302	273	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent	12	346	362	494	RowList	-	-
part	window/left-panel/conversations/list/recent/small-heading	12	346	362	18	-	share=grows	Recent
part	window/left-panel/conversations/list/recent/row-1	12	368	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-1/mark	20	383	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-1/text	44	372	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ ~/Code/cosmic-term · Claude
part	window/left-panel/conversations/list/recent/row-1/trailing	302	375	64	32	-	share=fixed	12 min
part	window/left-panel/conversations/list/recent/row-2	12	418	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-2/mark	20	443	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-2/text	44	422	250	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm
part	window/left-panel/conversations/list/recent/row-2/trailing	302	435	64	32	-	share=fixed	40 min
part	window/left-panel/conversations/list/recent/row-3	12	488	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-3/mark	20	503	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-3/text	44	492	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ ~/Pots · Codex · on willow
part	window/left-panel/conversations/list/recent/row-3/trailing	302	495	64	32	-	share=fixed	3 h
part	window/left-panel/conversations/list/recent/row-4	12	538	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-4/mark	20	553	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-4/text	44	542	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ ~/Code/tides · Claude · on elm
part	window/left-panel/conversations/list/recent/row-4/trailing	302	545	64	32	-	share=fixed	5 h
part	window/left-panel/conversations/list/recent/row-5	12	588	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-5/mark	20	603	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-5/text	44	592	250	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ ~/desktop-files · Claude · on pine
part	window/left-panel/conversations/list/recent/row-5/trailing	302	595	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent/row-6	12	638	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-6/mark	20	663	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-6/text	44	642	250	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots ¶ ~/Code/household-ui · Claude
part	window/left-panel/conversations/list/recent/row-6/trailing	302	655	64	32	-	share=fixed	2 d
part	window/left-panel/conversations/list/recent/row-7	12	708	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-7/mark	20	723	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-7/text	44	712	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm
part	window/left-panel/conversations/list/recent/row-7/trailing	302	715	64	32	-	share=fixed	3 d
part	window/left-panel/conversations/list/recent/row-8	12	758	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-8/mark	20	773	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-8/text	44	762	250	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow ¶ ~/Code/household-kit · Claude
part	window/left-panel/conversations/list/recent/row-8/trailing	302	765	64	32	-	share=fixed	4 d
part	window/left-panel/conversations/list/recent/more	12	808	362	32	Toolbar	share=grows	Show 20 more
part	window/left-panel/conversations/list/disclosure-line	12	864	362	32	-	-	2
part	window/left-panel/conversations/list/disclosure-line/label	44	870	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
part	window/content	386	0	714	800	-	floor=content;share=grows	window/content (tab strip and the view in front)
frame	window/left-panel	1	Preferred	386x800	-	open=Conversations	Panel	floor=left-panel/header;share=shrinks	-
part	window/left-panel/header	12	12	362	46	Toolbar	ownRoot=true;share=grows;stage=1	-
part	window/left-panel/header/toggle	12	19	32	32	-	share=fixed	-
part	window/left-panel/header/doors	44	12	330	46	Toolbar	share=fixed	-
part	window/left-panel/header/doors/open	44	12	47	46	-	-	Open
part	window/left-panel/header/doors/conversations	91	12	96	46	-	-	Conversations
part	window/left-panel/header/doors/shared	187	12	56	46	-	-	Shared
part	window/left-panel/header/doors/projects	243	12	61	46	-	-	Projects
part	window/left-panel/header/doors/machines	304	12	70	46	-	-	Machines
part	window/left-panel/conversations	12	70	362	718	GroupRelated	share=grows	-
part	window/left-panel/conversations/above	12	70	362	32	GroupRelated	height=fixed	-
part	window/left-panel/conversations/above/search	12	70	318	32	-	share=grows	Search
part	window/left-panel/conversations/above/tools	342	70	32	32	Toolbar	share=fixed	-
part	window/left-panel/conversations/list	12	114	362	674	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	window/left-panel/conversations/list/pinned	12	114	362	208	RowList	-	-
part	window/left-panel/conversations/list/pinned/small-heading	12	114	362	18	-	share=grows	Pinned
part	window/left-panel/conversations/list/pinned/row-1	12	136	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-1/mark	20	161	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-1/text	44	140	250	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	window/left-panel/conversations/list/pinned/row-1/trailing	302	153	64	32	-	share=fixed	2 h
part	window/left-panel/conversations/list/pinned/row-2	12	206	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-2/mark	20	221	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-2/text	44	210	250	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ ~/Code/household-kit · Claude · tests pass
part	window/left-panel/conversations/list/pinned/row-2/trailing	302	213	64	32	-	share=fixed	5 min
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls	302	213	64	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/pin	302	213	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/archive	334	213	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-3	12	256	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-3/mark	20	281	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-3/text	44	260	250	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ ~/Code/cosmic-term · Codex · on pine
part	window/left-panel/conversations/list/pinned/row-3/trailing	302	273	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent	12	346	362	494	RowList	-	-
part	window/left-panel/conversations/list/recent/small-heading	12	346	362	18	-	share=grows	Recent
part	window/left-panel/conversations/list/recent/row-1	12	368	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-1/mark	20	383	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-1/text	44	372	250	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ ~/Code/cosmic-term · Claude
part	window/left-panel/conversations/list/recent/row-1/trailing	302	375	64	32	-	share=fixed	12 min
part	window/left-panel/conversations/list/recent/row-2	12	418	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-2/mark	20	443	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-2/text	44	422	250	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm
part	window/left-panel/conversations/list/recent/row-2/trailing	302	435	64	32	-	share=fixed	40 min
part	window/left-panel/conversations/list/recent/row-3	12	488	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-3/mark	20	503	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-3/text	44	492	250	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ ~/Pots · Codex · on willow
part	window/left-panel/conversations/list/recent/row-3/trailing	302	495	64	32	-	share=fixed	3 h
part	window/left-panel/conversations/list/recent/row-4	12	538	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-4/mark	20	553	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-4/text	44	542	250	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ ~/Code/tides · Claude · on elm
part	window/left-panel/conversations/list/recent/row-4/trailing	302	545	64	32	-	share=fixed	5 h
part	window/left-panel/conversations/list/recent/row-5	12	588	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-5/mark	20	603	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-5/text	44	592	250	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ ~/desktop-files · Claude · on pine
part	window/left-panel/conversations/list/recent/row-5/trailing	302	595	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent/row-6	12	638	362	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-6/mark	20	663	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-6/text	44	642	250	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots ¶ ~/Code/household-ui · Claude
part	window/left-panel/conversations/list/recent/row-6/trailing	302	655	64	32	-	share=fixed	2 d
part	window/left-panel/conversations/list/recent/row-7	12	708	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-7/mark	20	723	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-7/text	44	712	250	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm
part	window/left-panel/conversations/list/recent/row-7/trailing	302	715	64	32	-	share=fixed	3 d
part	window/left-panel/conversations/list/recent/row-8	12	758	362	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-8/mark	20	773	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-8/text	44	762	250	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow ¶ ~/Code/household-kit · Claude
part	window/left-panel/conversations/list/recent/row-8/trailing	302	765	64	32	-	share=fixed	4 d
part	window/left-panel/conversations/list/recent/more	12	808	362	32	Toolbar	share=grows	Show 20 more
part	window/left-panel/conversations/list/disclosure-line	12	864	362	32	-	-	2
part	window/left-panel/conversations/list/disclosure-line/label	44	870	281	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
frame	window	2	Preferred	360x800	-	open=Conversations	Split	-	-
part	window/content	0	0	360	800	-	floor=content;share=grows	window/content (tab strip and the view in front)
part	window/left-panel	0	0	360	800	Panel	align=start;attached=over;height=ranges;share=grows;to=toggle	-
part	window/left-panel/header	12	12	336	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	window/left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	window/left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	window/left-panel/header/doors/open	44	12	40	32	-	-	-
part	window/left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	window/left-panel/header/doors/shared	124	12	40	32	-	-	-
part	window/left-panel/header/doors/projects	164	12	40	32	-	-	-
part	window/left-panel/header/doors/machines	204	12	40	32	-	-	-
part	window/left-panel/conversations	12	56	336	732	GroupRelated	share=grows	-
part	window/left-panel/conversations/above	12	56	336	32	GroupRelated	height=fixed	-
part	window/left-panel/conversations/above/search	12	56	292	32	-	share=grows	Search
part	window/left-panel/conversations/above/tools	316	56	32	32	Toolbar	share=fixed	-
part	window/left-panel/conversations/list	12	100	336	688	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	window/left-panel/conversations/list/pinned	12	100	336	208	RowList	-	-
part	window/left-panel/conversations/list/pinned/small-heading	12	100	336	18	-	share=grows	Pinned
part	window/left-panel/conversations/list/pinned/row-1	12	122	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-1/mark	20	147	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-1/text	44	126	224	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	window/left-panel/conversations/list/pinned/row-1/trailing	276	139	64	32	-	share=fixed	2 h
part	window/left-panel/conversations/list/pinned/row-2	12	192	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-2/mark	20	207	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-2/text	44	196	224	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ ~/Code/household-kit · Claude · tests pass
part	window/left-panel/conversations/list/pinned/row-2/trailing	276	199	64	32	-	share=fixed	5 min
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls	276	199	64	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/pin	276	199	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/archive	308	199	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-3	12	242	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-3/mark	20	267	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-3/text	44	246	224	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ ~/Code/cosmic-term · Codex · on pine
part	window/left-panel/conversations/list/pinned/row-3/trailing	276	259	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent	12	332	336	494	RowList	-	-
part	window/left-panel/conversations/list/recent/small-heading	12	332	336	18	-	share=grows	Recent
part	window/left-panel/conversations/list/recent/row-1	12	354	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-1/mark	20	369	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-1/text	44	358	224	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ ~/Code/cosmic-term · Claude
part	window/left-panel/conversations/list/recent/row-1/trailing	276	361	64	32	-	share=fixed	12 min
part	window/left-panel/conversations/list/recent/row-2	12	404	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-2/mark	20	429	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-2/text	44	408	224	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm
part	window/left-panel/conversations/list/recent/row-2/trailing	276	421	64	32	-	share=fixed	40 min
part	window/left-panel/conversations/list/recent/row-3	12	474	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-3/mark	20	489	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-3/text	44	478	224	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ ~/Pots · Codex · on willow
part	window/left-panel/conversations/list/recent/row-3/trailing	276	481	64	32	-	share=fixed	3 h
part	window/left-panel/conversations/list/recent/row-4	12	524	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-4/mark	20	539	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-4/text	44	528	224	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ ~/Code/tides · Claude · on elm
part	window/left-panel/conversations/list/recent/row-4/trailing	276	531	64	32	-	share=fixed	5 h
part	window/left-panel/conversations/list/recent/row-5	12	574	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-5/mark	20	589	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-5/text	44	578	224	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ ~/desktop-files · Claude · on pine
part	window/left-panel/conversations/list/recent/row-5/trailing	276	581	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent/row-6	12	624	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-6/mark	20	649	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-6/text	44	628	224	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots ¶ ~/Code/household-ui · Claude
part	window/left-panel/conversations/list/recent/row-6/trailing	276	641	64	32	-	share=fixed	2 d
part	window/left-panel/conversations/list/recent/row-7	12	694	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-7/mark	20	709	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-7/text	44	698	224	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm
part	window/left-panel/conversations/list/recent/row-7/trailing	276	701	64	32	-	share=fixed	3 d
part	window/left-panel/conversations/list/recent/row-8	12	744	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-8/mark	20	759	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-8/text	44	748	224	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow ¶ ~/Code/household-kit · Claude
part	window/left-panel/conversations/list/recent/row-8/trailing	276	751	64	32	-	share=fixed	4 d
part	window/left-panel/conversations/list/recent/more	12	794	336	32	Toolbar	share=grows	Show 20 more
part	window/left-panel/conversations/list/disclosure-line	12	850	336	32	-	-	2
part	window/left-panel/conversations/list/disclosure-line/label	44	856	255	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
frame	window/left-panel	1	Preferred	360x800	-	open=Conversations	Panel	align=start;attached=over;height=ranges;share=grows;to=toggle	-
part	window/left-panel/header	12	12	336	32	Toolbar	ownRoot=true;share=grows;stage=2	-
part	window/left-panel/header/toggle	12	12	32	32	-	share=fixed	-
part	window/left-panel/header/doors	44	12	200	32	Toolbar	share=fixed	-
part	window/left-panel/header/doors/open	44	12	40	32	-	-	-
part	window/left-panel/header/doors/conversations	84	12	40	32	-	-	-
part	window/left-panel/header/doors/shared	124	12	40	32	-	-	-
part	window/left-panel/header/doors/projects	164	12	40	32	-	-	-
part	window/left-panel/header/doors/machines	204	12	40	32	-	-	-
part	window/left-panel/conversations	12	56	336	732	GroupRelated	share=grows	-
part	window/left-panel/conversations/above	12	56	336	32	GroupRelated	height=fixed	-
part	window/left-panel/conversations/above/search	12	56	292	32	-	share=grows	Search
part	window/left-panel/conversations/above/tools	316	56	32	32	Toolbar	share=fixed	-
part	window/left-panel/conversations/list	12	100	336	688	GroupSeparate	floorHeight=small-heading + conversation-row;height=ranges;overflow=scrolls;share=grows	-
part	window/left-panel/conversations/list/pinned	12	100	336	208	RowList	-	-
part	window/left-panel/conversations/list/pinned/small-heading	12	100	336	18	-	share=grows	Pinned
part	window/left-panel/conversations/list/pinned/row-1	12	122	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-1/mark	20	147	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-1/text	44	126	224	58	-	floor=label;grows=true;share=shrinks	Reading list for copper plates of old maps over the centuries: where the atlas begins ¶ ~/Code/atlas · Claude · on elm
part	window/left-panel/conversations/list/pinned/row-1/trailing	276	139	64	32	-	share=fixed	2 h
part	window/left-panel/conversations/list/pinned/row-2	12	192	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-2/mark	20	207	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-2/text	44	196	224	38	-	floor=label;grows=true;share=shrinks	Household layout engine ¶ ~/Code/household-kit · Claude · tests pass
part	window/left-panel/conversations/list/pinned/row-2/trailing	276	199	64	32	-	share=fixed	5 min
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls	276	199	64	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/pin	276	199	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-2/trailing/controls/archive	308	199	32	32	-	-	-
part	window/left-panel/conversations/list/pinned/row-3	12	242	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/pinned/row-3/mark	20	267	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/pinned/row-3/text	44	246	224	58	-	floor=label;grows=true;share=shrinks	Praetorium: lists of conversations and the tab strip as their room changes ¶ ~/Code/cosmic-term · Codex · on pine
part	window/left-panel/conversations/list/pinned/row-3/trailing	276	259	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent	12	332	336	494	RowList	-	-
part	window/left-panel/conversations/list/recent/small-heading	12	332	336	18	-	share=grows	Recent
part	window/left-panel/conversations/list/recent/row-1	12	354	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-1/mark	20	369	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-1/text	44	358	224	38	-	floor=label;grows=true;share=shrinks	Settings page stages ¶ ~/Code/cosmic-term · Claude
part	window/left-panel/conversations/list/recent/row-1/trailing	276	361	64	32	-	share=fixed	12 min
part	window/left-panel/conversations/list/recent/row-2	12	404	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-2/mark	20	429	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-2/text	44	408	224	58	-	floor=label;grows=true;share=shrinks	Chapter 10: the third example of the set, worked again by hand and checked ¶ ~/Documents/Atlas · Claude · on elm
part	window/left-panel/conversations/list/recent/row-2/trailing	276	421	64	32	-	share=fixed	40 min
part	window/left-panel/conversations/list/recent/row-3	12	474	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-3/mark	20	489	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-3/text	44	478	224	38	-	floor=label;grows=true;share=shrinks	Pot shapes from photos ¶ ~/Pots · Codex · on willow
part	window/left-panel/conversations/list/recent/row-3/trailing	276	481	64	32	-	share=fixed	3 h
part	window/left-panel/conversations/list/recent/row-4	12	524	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-4/mark	20	539	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-4/text	44	528	224	38	-	floor=label;grows=true;share=shrinks	Tide app: the week view ¶ ~/Code/tides · Claude · on elm
part	window/left-panel/conversations/list/recent/row-4/trailing	276	531	64	32	-	share=fixed	5 h
part	window/left-panel/conversations/list/recent/row-5	12	574	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-5/mark	20	589	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-5/text	44	578	224	38	-	floor=label;grows=true;share=shrinks	Backups on pine ¶ ~/desktop-files · Claude · on pine
part	window/left-panel/conversations/list/recent/row-5/trailing	276	581	64	32	-	share=fixed	1 d
part	window/left-panel/conversations/list/recent/row-6	12	624	336	66	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-6/mark	20	649	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-6/text	44	628	224	58	-	floor=label;grows=true;share=shrinks	Icon marks: the applet method for small counts and dots ¶ ~/Code/household-ui · Claude
part	window/left-panel/conversations/list/recent/row-6/trailing	276	641	64	32	-	share=fixed	2 d
part	window/left-panel/conversations/list/recent/row-7	12	694	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-7/mark	20	709	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-7/text	44	698	224	38	-	floor=label;grows=true;share=shrinks	Garden seed order ¶ ~/Documents/Atlas · Codex · on elm
part	window/left-panel/conversations/list/recent/row-7/trailing	276	701	64	32	-	share=fixed	3 d
part	window/left-panel/conversations/list/recent/row-8	12	744	336	46	DenseRow	ownRoot=true;stage=1	-
part	window/left-panel/conversations/list/recent/row-8/mark	20	759	16	16	-	share=fixed;width=16	-
part	window/left-panel/conversations/list/recent/row-8/text	44	748	224	38	-	floor=label;grows=true;share=shrinks	Tab strip overflow ¶ ~/Code/household-kit · Claude
part	window/left-panel/conversations/list/recent/row-8/trailing	276	751	64	32	-	share=fixed	4 d
part	window/left-panel/conversations/list/recent/more	12	794	336	32	Toolbar	share=grows	Show 20 more
part	window/left-panel/conversations/list/disclosure-line	12	850	336	32	-	-	2
part	window/left-panel/conversations/list/disclosure-line/label	44	856	255	20	-	cut=ellipsis;floor=label;grows=true;share=shrinks	Archived
