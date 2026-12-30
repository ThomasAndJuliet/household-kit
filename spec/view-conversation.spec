# page	View: Conversation
# source	5d19eb25f974ee11c80f47f1a4cf068ab97c2f3aa436c537e5d91a1a52d84103
# tool	figcraft-cli 0.21.0
frame	reading	1	Preferred	700x800	Stage=1	-	Page	margins=wide;ownRoot=true	-
part	reading/column	24	0	644	800	-	cap=measure;share=grows	-
part	reading/column/transcript	24	0	644	214	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	reading/column/transcript/user-turn	24	-132	644	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	reading/column/transcript/reply	24	-46	644	206	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	reading/column/transcript/reply/code	24	74	644	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	reading/column/transcript/tool-call	24	176	644	38	-	share=grows	Bash  cargo test -p household-layout
part	reading/column/requests	24	226	644	384	GroupRelated	-	-
part	reading/column/requests/step	24	226	644	158	-	-	Step under way: running the tests
part	reading/column/requests/step/body	41	287	610	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout\n   Compiling household-layout v0.1.0\n     Running unittests src/lib.rs\ntest plan::wrapped_text_height ... ok\ntest plan::ranges_to_floor ... ok
part	reading/column/requests/permission	24	396	644	214	-	-	Run command outside sandbox?
part	reading/column/requests/permission/body	41	457	610	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	reading/column/requests/permission/actions	41	561	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	reading/column/composer	24	622	644	178	-	-	-
part	reading/column/composer/ribbon	36	634	620	26	-	ownRoot=true;stage=1	-
part	reading/column/composer/ribbon/counts	36	634	164	26	-	-	-
part	reading/column/composer/ribbon/counts/files	36	634	49	26	-	-	2 files
part	reading/column/composer/ribbon/counts/folders	85	634	60	26	-	-	1 folder
part	reading/column/composer/ribbon/counts/tasks	145	634	55	26	-	-	3 tasks
part	reading/column/composer/ribbon/status	200	638	159	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	reading/column/composer/ribbon/gap	359	634	183	26	-	share=grows	-
part	reading/column/composer/ribbon/actions	542	634	114	26	-	share=fixed	-
part	reading/column/composer/ribbon/actions/time	542	634	40	26	-	-	0:42
part	reading/column/composer/ribbon/actions/spinner	582	639	32	16	-	-	-
part	reading/column/composer/ribbon/actions/stop	614	634	42	26	-	-	Stop
part	reading/column/composer/text	36	672	620	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	reading/column/composer/toolbar	36	756	620	32	-	ownRoot=true;stage=1	-
part	reading/column/composer/toolbar/choices	36	756	281	32	-	-	-
part	reading/column/composer/toolbar/choices/model	36	756	107	32	-	-	Opus 5.5
part	reading/column/composer/toolbar/choices/effort	151	756	79	32	-	-	High
part	reading/column/composer/toolbar/choices/mode	238	756	79	32	-	-	Auto
part	reading/column/composer/toolbar/gap	317	756	121	32	-	share=grows	-
part	reading/column/composer/toolbar/tools	438	756	128	32	-	-	-
part	reading/column/composer/toolbar/tools/screenshot	438	756	32	32	-	-	-
part	reading/column/composer/toolbar/tools/cerea	470	756	32	32	-	-	-
part	reading/column/composer/toolbar/tools/stash	502	756	32	32	-	-	-
part	reading/column/composer/toolbar/tools/attach	534	756	32	32	-	-	-
part	reading/column/composer/toolbar/gap-send	566	756	24	32	-	-	-
part	reading/column/composer/toolbar/send	590	756	66	32	-	compacts=never;share=fixed	-
part	reading/column/composer/toolbar/send/button	590	756	66	32	-	-	Send
part	reading/rail	692	0	8	800	-	share=fixed	-
frame	reading	2	Preferred	520x800	Stage=2	-	Page	margins=tight;ownRoot=true	-
part	reading/column	12	0	488	800	-	cap=measure;share=grows	-
part	reading/column/transcript	12	0	488	214	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	reading/column/transcript/user-turn	12	-156	488	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	reading/column/transcript/reply	12	-70	488	230	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	reading/column/transcript/reply/code	12	74	488	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	reading/column/transcript/tool-call	12	176	488	38	-	share=grows	Bash  cargo test -p household-layout
part	reading/column/requests	12	226	488	384	GroupRelated	-	-
part	reading/column/requests/step	12	226	488	158	-	-	Step under way: running the tests
part	reading/column/requests/step/body	29	287	454	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout\n   Compiling household-layout v0.1.0\n     Running unittests src/lib.rs\ntest plan::wrapped_text_height ... ok\ntest plan::ranges_to_floor ... ok
part	reading/column/requests/permission	12	396	488	214	-	-	Run command outside sandbox?
part	reading/column/requests/permission/body	29	457	454	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	reading/column/requests/permission/actions	29	561	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	reading/column/composer	12	622	488	178	-	-	-
part	reading/column/composer/ribbon	24	634	464	26	-	ownRoot=true;stage=1	-
part	reading/column/composer/ribbon/counts	24	634	164	26	-	-	-
part	reading/column/composer/ribbon/counts/files	24	634	49	26	-	-	2 files
part	reading/column/composer/ribbon/counts/folders	73	634	60	26	-	-	1 folder
part	reading/column/composer/ribbon/counts/tasks	133	634	55	26	-	-	3 tasks
part	reading/column/composer/ribbon/status	188	638	159	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	reading/column/composer/ribbon/gap	347	634	27	26	-	share=grows	-
part	reading/column/composer/ribbon/actions	374	634	114	26	-	share=fixed	-
part	reading/column/composer/ribbon/actions/time	374	634	40	26	-	-	0:42
part	reading/column/composer/ribbon/actions/spinner	414	639	32	16	-	-	-
part	reading/column/composer/ribbon/actions/stop	446	634	42	26	-	-	Stop
part	reading/column/composer/text	24	672	464	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	reading/column/composer/toolbar	24	756	464	32	-	ownRoot=true;stage=2	-
part	reading/column/composer/toolbar/choices	24	756	136	32	-	-	-
part	reading/column/composer/toolbar/choices/model	24	756	40	32	-	-	-
part	reading/column/composer/toolbar/choices/effort	72	756	40	32	-	-	-
part	reading/column/composer/toolbar/choices/mode	120	756	40	32	-	-	-
part	reading/column/composer/toolbar/gap	160	756	110	32	-	share=grows	-
part	reading/column/composer/toolbar/tools	270	756	128	32	-	-	-
part	reading/column/composer/toolbar/tools/screenshot	270	756	32	32	-	-	-
part	reading/column/composer/toolbar/tools/cerea	302	756	32	32	-	-	-
part	reading/column/composer/toolbar/tools/stash	334	756	32	32	-	-	-
part	reading/column/composer/toolbar/tools/attach	366	756	32	32	-	-	-
part	reading/column/composer/toolbar/gap-send	398	756	24	32	-	-	-
part	reading/column/composer/toolbar/send	422	756	66	32	-	compacts=never;share=fixed	-
part	reading/column/composer/toolbar/send/button	422	756	66	32	-	-	Send
part	reading/rail	512	0	8	800	-	share=fixed	-
frame	conversation	-	Preferred	700x800	Level=Preferred	-	-	floor=conversation;grows=true;share=shrinks	-
part	conversation/reading	0	0	700	800	Page	margins=wide;ownRoot=true;stage=1	-
part	conversation/reading/column	24	0	644	800	-	cap=measure;share=grows	-
part	conversation/reading/column/transcript	24	0	644	214	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	conversation/reading/column/transcript/user-turn	24	-132	644	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	conversation/reading/column/transcript/reply	24	-46	644	206	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	conversation/reading/column/transcript/reply/code	24	74	644	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	conversation/reading/column/transcript/tool-call	24	176	644	38	-	share=grows	Bash  cargo test -p household-layout
part	conversation/reading/column/requests	24	226	644	384	GroupRelated	-	-
part	conversation/reading/column/requests/step	24	226	644	158	-	-	Step under way: running the tests
part	conversation/reading/column/requests/step/body	41	287	610	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout\n   Compiling household-layout v0.1.0\n     Running unittests src/lib.rs\ntest plan::wrapped_text_height ... ok\ntest plan::ranges_to_floor ... ok
part	conversation/reading/column/requests/permission	24	396	644	214	-	-	Run command outside sandbox?
part	conversation/reading/column/requests/permission/body	41	457	610	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	conversation/reading/column/requests/permission/actions	41	561	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	conversation/reading/column/composer	24	622	644	178	-	-	-
part	conversation/reading/column/composer/ribbon	36	634	620	26	-	ownRoot=true;stage=1	-
part	conversation/reading/column/composer/ribbon/counts	36	634	164	26	-	-	-
part	conversation/reading/column/composer/ribbon/counts/files	36	634	49	26	-	-	2 files
part	conversation/reading/column/composer/ribbon/counts/folders	85	634	60	26	-	-	1 folder
part	conversation/reading/column/composer/ribbon/counts/tasks	145	634	55	26	-	-	3 tasks
part	conversation/reading/column/composer/ribbon/status	200	638	159	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	conversation/reading/column/composer/ribbon/gap	359	634	183	26	-	share=grows	-
part	conversation/reading/column/composer/ribbon/actions	542	634	114	26	-	share=fixed	-
part	conversation/reading/column/composer/ribbon/actions/time	542	634	40	26	-	-	0:42
part	conversation/reading/column/composer/ribbon/actions/spinner	582	639	32	16	-	-	-
part	conversation/reading/column/composer/ribbon/actions/stop	614	634	42	26	-	-	Stop
part	conversation/reading/column/composer/text	36	672	620	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	conversation/reading/column/composer/toolbar	36	756	620	32	-	ownRoot=true;stage=1	-
part	conversation/reading/column/composer/toolbar/choices	36	756	281	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/model	36	756	107	32	-	-	Opus 5.5
part	conversation/reading/column/composer/toolbar/choices/effort	151	756	79	32	-	-	High
part	conversation/reading/column/composer/toolbar/choices/mode	238	756	79	32	-	-	Auto
part	conversation/reading/column/composer/toolbar/gap	317	756	121	32	-	share=grows	-
part	conversation/reading/column/composer/toolbar/tools	438	756	128	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/screenshot	438	756	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/cerea	470	756	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/stash	502	756	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/attach	534	756	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap-send	566	756	24	32	-	-	-
part	conversation/reading/column/composer/toolbar/send	590	756	66	32	-	compacts=never;share=fixed	-
part	conversation/reading/column/composer/toolbar/send/button	590	756	66	32	-	-	Send
part	conversation/reading/rail	692	0	8	800	-	share=fixed	-
frame	conversation	-	Mild	520x600	Level=Mild	-	-	floor=conversation;grows=true;share=shrinks	-
part	conversation/reading	0	0	520	600	Page	margins=tight;ownRoot=true;stage=2	-
part	conversation/reading/column	12	0	488	600	-	cap=measure;share=grows	-
part	conversation/reading/column/transcript	12	0	488	204	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	conversation/reading/column/transcript/user-turn	12	-166	488	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	conversation/reading/column/transcript/reply	12	-80	488	230	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	conversation/reading/column/transcript/reply/code	12	64	488	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	conversation/reading/column/transcript/tool-call	12	166	488	38	-	share=grows	Bash  cargo test -p household-layout
part	conversation/reading/column/requests	12	216	488	194	GroupRelated	-	-
part	conversation/reading/column/requests/permission	12	216	488	194	-	-	Run command outside sandbox?
part	conversation/reading/column/requests/permission/body	29	277	454	60	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	conversation/reading/column/requests/permission/actions	29	361	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	conversation/reading/column/composer	12	422	488	178	-	-	-
part	conversation/reading/column/composer/ribbon	24	434	464	26	-	ownRoot=true;stage=1	-
part	conversation/reading/column/composer/ribbon/counts	24	434	164	26	-	-	-
part	conversation/reading/column/composer/ribbon/counts/files	24	434	49	26	-	-	2 files
part	conversation/reading/column/composer/ribbon/counts/folders	73	434	60	26	-	-	1 folder
part	conversation/reading/column/composer/ribbon/counts/tasks	133	434	55	26	-	-	3 tasks
part	conversation/reading/column/composer/ribbon/step	188	438	98.77	18	-	cut=ellipsis;floor=word;share=shrinks	Reading notes.md
part	conversation/reading/column/composer/ribbon/step/icon	196	439	16	16	-	-	-
part	conversation/reading/column/composer/ribbon/status	286.77	438	87.23	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	conversation/reading/column/composer/ribbon/gap	374	434	0	26	-	share=grows	-
part	conversation/reading/column/composer/ribbon/actions	374	434	114	26	-	share=fixed	-
part	conversation/reading/column/composer/ribbon/actions/time	374	434	40	26	-	-	0:42
part	conversation/reading/column/composer/ribbon/actions/spinner	414	439	32	16	-	-	-
part	conversation/reading/column/composer/ribbon/actions/stop	446	434	42	26	-	-	Stop
part	conversation/reading/column/composer/text	24	472	464	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	conversation/reading/column/composer/toolbar	24	556	464	32	-	ownRoot=true;stage=2	-
part	conversation/reading/column/composer/toolbar/choices	24	556	136	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/model	24	556	40	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/effort	72	556	40	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/mode	120	556	40	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap	160	556	110	32	-	share=grows	-
part	conversation/reading/column/composer/toolbar/tools	270	556	128	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/screenshot	270	556	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/cerea	302	556	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/stash	334	556	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/attach	366	556	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap-send	398	556	24	32	-	-	-
part	conversation/reading/column/composer/toolbar/send	422	556	66	32	-	compacts=never;share=fixed	-
part	conversation/reading/column/composer/toolbar/send/button	422	556	66	32	-	-	Send
part	conversation/reading/rail	512	0	8	600	-	share=fixed	-
frame	conversation	-	Strong	520x400	Level=Strong	-	-	floor=conversation;grows=true;share=shrinks	-
part	conversation/reading	0	0	520	400	Page	margins=tight;ownRoot=true;stage=2	-
part	conversation/reading/column	12	0	488	400	-	cap=measure;share=grows	-
part	conversation/reading/column/requests	12	16	488	194	GroupRelated	-	-
part	conversation/reading/column/requests/permission	12	16	488	194	-	-	Run command outside sandbox?
part	conversation/reading/column/requests/permission/body	29	77	454	60	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	conversation/reading/column/requests/permission/actions	29	161	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	conversation/reading/column/composer	12	222	488	178	-	-	-
part	conversation/reading/column/composer/ribbon	24	234	464	26	-	ownRoot=true;stage=1	-
part	conversation/reading/column/composer/ribbon/counts	24	234	164	26	-	-	-
part	conversation/reading/column/composer/ribbon/counts/files	24	234	49	26	-	-	2 files
part	conversation/reading/column/composer/ribbon/counts/folders	73	234	60	26	-	-	1 folder
part	conversation/reading/column/composer/ribbon/counts/tasks	133	234	55	26	-	-	3 tasks
part	conversation/reading/column/composer/ribbon/step	188	238	98.77	18	-	cut=ellipsis;floor=word;share=shrinks	Reading notes.md
part	conversation/reading/column/composer/ribbon/step/icon	196	239	16	16	-	-	-
part	conversation/reading/column/composer/ribbon/status	286.77	238	87.23	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	conversation/reading/column/composer/ribbon/gap	374	234	0	26	-	share=grows	-
part	conversation/reading/column/composer/ribbon/actions	374	234	114	26	-	share=fixed	-
part	conversation/reading/column/composer/ribbon/actions/time	374	234	40	26	-	-	0:42
part	conversation/reading/column/composer/ribbon/actions/spinner	414	239	32	16	-	-	-
part	conversation/reading/column/composer/ribbon/actions/stop	446	234	42	26	-	-	Stop
part	conversation/reading/column/composer/text	24	272	464	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	conversation/reading/column/composer/toolbar	24	356	464	32	-	ownRoot=true;stage=2	-
part	conversation/reading/column/composer/toolbar/choices	24	356	136	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/model	24	356	40	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/effort	72	356	40	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/mode	120	356	40	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap	160	356	110	32	-	share=grows	-
part	conversation/reading/column/composer/toolbar/tools	270	356	128	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/screenshot	270	356	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/cerea	302	356	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/stash	334	356	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/attach	366	356	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap-send	398	356	24	32	-	-	-
part	conversation/reading/column/composer/toolbar/send	422	356	66	32	-	compacts=never;share=fixed	-
part	conversation/reading/column/composer/toolbar/send/button	422	356	66	32	-	-	Send
part	conversation/reading/rail	512	0	8	400	-	share=fixed	-
frame	conversation	-	AllPermitted	360x180	Level=AllPermitted	-	-	floor=conversation;grows=true;share=shrinks	-
part	conversation/reading	0	0	360	180	Page	margins=tight;ownRoot=true;stage=2	-
part	conversation/reading/column	12	0	328	180	-	cap=measure;share=grows	-
part	conversation/reading/column/composer	12	26	328	154	-	-	-
part	conversation/reading/column/composer/ribbon	24	38	304	26	-	ownRoot=true;stage=4	-
part	conversation/reading/column/composer/ribbon/counts	24	38	23	26	-	-	-
part	conversation/reading/column/composer/ribbon/counts/total	24	38	23	26	-	-	6
part	conversation/reading/column/composer/ribbon/gap	47	38	135	26	-	share=grows	-
part	conversation/reading/column/composer/ribbon/actions	182	38	146	26	-	share=fixed	-
part	conversation/reading/column/composer/ribbon/actions/request	182	43	32	16	-	-	-
part	conversation/reading/column/composer/ribbon/actions/time	214	38	40	26	-	-	0:42
part	conversation/reading/column/composer/ribbon/actions/spinner	254	43	32	16	-	-	-
part	conversation/reading/column/composer/ribbon/actions/stop	286	38	42	26	-	-	Stop
part	conversation/reading/column/composer/text	24	76	304	48	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	conversation/reading/column/composer/toolbar	16	136	312	32	-	ownRoot=true;stage=3	-
part	conversation/reading/column/composer/toolbar/choices	16	136	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/choices/menu	16	136	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap	48	136	158	32	-	share=grows	-
part	conversation/reading/column/composer/toolbar/tools	206	136	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/tools/menu	206	136	32	32	-	-	-
part	conversation/reading/column/composer/toolbar/gap-send	238	136	24	32	-	-	-
part	conversation/reading/column/composer/toolbar/send	262	136	66	32	-	compacts=never;share=fixed	-
part	conversation/reading/column/composer/toolbar/send/button	262	136	66	32	-	-	Send
part	conversation/reading/rail	352	0	8	180	-	share=fixed	-
frame	pane	-	Preferred	520x800	-	-	Split	form=alone	-
part	pane/conversation	0	0	520	800	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	520	800	Page	margins=wide;ownRoot=true;stage=2	-
part	pane/conversation/reading/column	12	0	488	800	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/transcript	12	0	488	214	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	pane/conversation/reading/column/transcript/user-turn	12	-156	488	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	pane/conversation/reading/column/transcript/reply	12	-70	488	230	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	pane/conversation/reading/column/transcript/reply/code	12	74	488	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	pane/conversation/reading/column/transcript/tool-call	12	176	488	38	-	share=grows	Bash  cargo test -p household-layout
part	pane/conversation/reading/column/requests	12	226	488	384	GroupRelated	-	-
part	pane/conversation/reading/column/requests/step	12	226	488	158	-	-	Step under way: running the tests
part	pane/conversation/reading/column/requests/step/body	29	287	454	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout\n   Compiling household-layout v0.1.0\n     Running unittests src/lib.rs\ntest plan::wrapped_text_height ... ok\ntest plan::ranges_to_floor ... ok
part	pane/conversation/reading/column/requests/permission	12	396	488	214	-	-	Run command outside sandbox?
part	pane/conversation/reading/column/requests/permission/body	29	457	454	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	pane/conversation/reading/column/requests/permission/actions	29	561	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	pane/conversation/reading/column/composer	12	622	488	178	-	-	-
part	pane/conversation/reading/column/composer/ribbon	24	634	464	26	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/ribbon/counts	24	634	164	26	-	-	-
part	pane/conversation/reading/column/composer/ribbon/counts/files	24	634	49	26	-	-	2 files
part	pane/conversation/reading/column/composer/ribbon/counts/folders	73	634	60	26	-	-	1 folder
part	pane/conversation/reading/column/composer/ribbon/counts/tasks	133	634	55	26	-	-	3 tasks
part	pane/conversation/reading/column/composer/ribbon/status	188	638	159	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	pane/conversation/reading/column/composer/ribbon/gap	347	634	27	26	-	share=grows	-
part	pane/conversation/reading/column/composer/ribbon/actions	374	634	114	26	-	share=fixed	-
part	pane/conversation/reading/column/composer/ribbon/actions/time	374	634	40	26	-	-	0:42
part	pane/conversation/reading/column/composer/ribbon/actions/spinner	414	639	32	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/actions/stop	446	634	42	26	-	-	Stop
part	pane/conversation/reading/column/composer/text	24	672	464	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	24	756	464	32	-	ownRoot=true;stage=2	-
part	pane/conversation/reading/column/composer/toolbar/choices	24	756	136	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/model	24	756	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/effort	72	756	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/mode	120	756	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap	160	756	110	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	270	756	128	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/screenshot	270	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/cerea	302	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/stash	334	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/attach	366	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	398	756	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	422	756	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	422	756	66	32	-	-	Send
part	pane/conversation/reading/rail	512	0	8	800	-	share=fixed	-
frame	pane	-	Preferred	1600x900	Arrangement=Beside;Level=Preferred	-	Split	form=beside	-
part	pane/conversation	0	0	952	900	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	952	900	Page	margins=wide;ownRoot=true;stage=1	-
part	pane/conversation/reading/column	56	0	832	900	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/transcript	56	0	832	748	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	pane/conversation/reading/column/transcript/user-turn	56	402	832	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	pane/conversation/reading/column/transcript/reply	56	488	832	206	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	pane/conversation/reading/column/transcript/reply/code	56	608	832	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	pane/conversation/reading/column/transcript/tool-call	56	710	832	38	-	share=grows	Bash  cargo test -p household-layout
part	pane/conversation/reading/column/composer	56	760	832	140	-	-	-
part	pane/conversation/reading/column/composer/text	68	772	808	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	68	856	808	32	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/toolbar/choices	68	856	281	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/model	68	856	107	32	-	-	Opus 5.5
part	pane/conversation/reading/column/composer/toolbar/choices/effort	183	856	79	32	-	-	High
part	pane/conversation/reading/column/composer/toolbar/choices/mode	270	856	79	32	-	-	Auto
part	pane/conversation/reading/column/composer/toolbar/gap	349	856	309	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	658	856	128	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/screenshot	658	856	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/cerea	690	856	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/stash	722	856	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/attach	754	856	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	786	856	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	810	856	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	810	856	66	32	-	-	Send
part	pane/conversation/reading/rail	944	0	8	900	-	share=fixed	-
part	pane/divider	952	0	8	900	-	share=fixed	-
part	pane/terminal	960	0	640	900	-	floor=terminal;share=shrinks;width=as last dragged	pane/terminal
frame	pane	-	Preferred	1100x860	Arrangement=Below;Level=Preferred	-	Split	form=below	-
part	pane/conversation	0	0	1100	552	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	1100	552	Page	margins=wide;ownRoot=true;stage=1	-
part	pane/conversation/reading/column	130	0	832	552	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/transcript	130	0	832	400	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	pane/conversation/reading/column/transcript/user-turn	130	54	832	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	pane/conversation/reading/column/transcript/reply	130	140	832	206	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	pane/conversation/reading/column/transcript/reply/code	130	260	832	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	pane/conversation/reading/column/transcript/tool-call	130	362	832	38	-	share=grows	Bash  cargo test -p household-layout
part	pane/conversation/reading/column/composer	130	412	832	140	-	-	-
part	pane/conversation/reading/column/composer/text	142	424	808	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	142	508	808	32	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/toolbar/choices	142	508	281	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/model	142	508	107	32	-	-	Opus 5.5
part	pane/conversation/reading/column/composer/toolbar/choices/effort	257	508	79	32	-	-	High
part	pane/conversation/reading/column/composer/toolbar/choices/mode	344	508	79	32	-	-	Auto
part	pane/conversation/reading/column/composer/toolbar/gap	423	508	309	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	732	508	128	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/screenshot	732	508	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/cerea	764	508	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/stash	796	508	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/attach	828	508	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	860	508	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	884	508	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	884	508	66	32	-	-	Send
part	pane/conversation/reading/rail	1092	0	8	552	-	share=fixed	-
part	pane/divider	0	552	1100	8	-	height=fixed;share=grows	-
part	pane/terminal	0	560	1100	300	-	floorHeight=terminal;height=as last dragged;share=grows	pane/terminal
frame	pane	-	Preferred	700x800	Arrangement=Alone;Level=Preferred	-	Split	form=alone	-
part	pane/conversation	0	0	700	800	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	700	800	Page	margins=wide;ownRoot=true;stage=1	-
part	pane/conversation/reading/column	24	0	644	800	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/transcript	24	0	644	214	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	pane/conversation/reading/column/transcript/user-turn	24	-132	644	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	pane/conversation/reading/column/transcript/reply	24	-46	644	206	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	pane/conversation/reading/column/transcript/reply/code	24	74	644	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	pane/conversation/reading/column/transcript/tool-call	24	176	644	38	-	share=grows	Bash  cargo test -p household-layout
part	pane/conversation/reading/column/requests	24	226	644	384	GroupRelated	-	-
part	pane/conversation/reading/column/requests/step	24	226	644	158	-	-	Step under way: running the tests
part	pane/conversation/reading/column/requests/step/body	41	287	610	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout\n   Compiling household-layout v0.1.0\n     Running unittests src/lib.rs\ntest plan::wrapped_text_height ... ok\ntest plan::ranges_to_floor ... ok
part	pane/conversation/reading/column/requests/permission	24	396	644	214	-	-	Run command outside sandbox?
part	pane/conversation/reading/column/requests/permission/body	41	457	610	80	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	pane/conversation/reading/column/requests/permission/actions	41	561	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	pane/conversation/reading/column/composer	24	622	644	178	-	-	-
part	pane/conversation/reading/column/composer/ribbon	36	634	620	26	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/ribbon/counts	36	634	164	26	-	-	-
part	pane/conversation/reading/column/composer/ribbon/counts/files	36	634	49	26	-	-	2 files
part	pane/conversation/reading/column/composer/ribbon/counts/folders	85	634	60	26	-	-	1 folder
part	pane/conversation/reading/column/composer/ribbon/counts/tasks	145	634	55	26	-	-	3 tasks
part	pane/conversation/reading/column/composer/ribbon/status	200	638	159	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	pane/conversation/reading/column/composer/ribbon/gap	359	634	183	26	-	share=grows	-
part	pane/conversation/reading/column/composer/ribbon/actions	542	634	114	26	-	share=fixed	-
part	pane/conversation/reading/column/composer/ribbon/actions/time	542	634	40	26	-	-	0:42
part	pane/conversation/reading/column/composer/ribbon/actions/spinner	582	639	32	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/actions/stop	614	634	42	26	-	-	Stop
part	pane/conversation/reading/column/composer/text	36	672	620	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	36	756	620	32	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/toolbar/choices	36	756	281	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/model	36	756	107	32	-	-	Opus 5.5
part	pane/conversation/reading/column/composer/toolbar/choices/effort	151	756	79	32	-	-	High
part	pane/conversation/reading/column/composer/toolbar/choices/mode	238	756	79	32	-	-	Auto
part	pane/conversation/reading/column/composer/toolbar/gap	317	756	121	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	438	756	128	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/screenshot	438	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/cerea	470	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/stash	502	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/attach	534	756	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	566	756	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	590	756	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	590	756	66	32	-	-	Send
part	pane/conversation/reading/rail	692	0	8	800	-	share=fixed	-
frame	pane	-	Mild	520x600	Arrangement=Alone;Level=Mild	-	Split	form=alone	-
part	pane/conversation	0	0	520	600	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	520	600	Page	margins=tight;ownRoot=true;stage=2	-
part	pane/conversation/reading/column	12	0	488	600	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/transcript	12	0	488	204	-	floorHeight=reading;height=ranges;overflow=scrolls	-
part	pane/conversation/reading/column/transcript/user-turn	12	-166	488	70	-	share=grows	You ¶ Check how household-layout handles wrapped text height.
part	pane/conversation/reading/column/transcript/reply	12	-80	488	230	-	-	The engine allocates widths top-down using Sharing weights, then asks each leaf for its height at that exact width so wrapped text never clips. ¶ A part that ranges in height says how little it can take. The column gives it the height left, and it scrolls inside itself.
part	pane/conversation/reading/column/transcript/reply/code	12	64	488	86	-	share=grows	let plan = child.plan(level, offer)?;\nassert!(plan.size().height >=\n    plan.minimum_height());
part	pane/conversation/reading/column/transcript/tool-call	12	166	488	38	-	share=grows	Bash  cargo test -p household-layout
part	pane/conversation/reading/column/requests	12	216	488	194	GroupRelated	-	-
part	pane/conversation/reading/column/requests/permission	12	216	488	194	-	-	Run command outside sandbox?
part	pane/conversation/reading/column/requests/permission/body	29	277	454	60	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	pane/conversation/reading/column/requests/permission/actions	29	361	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	pane/conversation/reading/column/composer	12	422	488	178	-	-	-
part	pane/conversation/reading/column/composer/ribbon	24	434	464	26	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/ribbon/counts	24	434	164	26	-	-	-
part	pane/conversation/reading/column/composer/ribbon/counts/files	24	434	49	26	-	-	2 files
part	pane/conversation/reading/column/composer/ribbon/counts/folders	73	434	60	26	-	-	1 folder
part	pane/conversation/reading/column/composer/ribbon/counts/tasks	133	434	55	26	-	-	3 tasks
part	pane/conversation/reading/column/composer/ribbon/step	188	438	98.77	18	-	cut=ellipsis;floor=word;share=shrinks	Reading notes.md
part	pane/conversation/reading/column/composer/ribbon/step/icon	196	439	16	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/status	286.77	438	87.23	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	pane/conversation/reading/column/composer/ribbon/gap	374	434	0	26	-	share=grows	-
part	pane/conversation/reading/column/composer/ribbon/actions	374	434	114	26	-	share=fixed	-
part	pane/conversation/reading/column/composer/ribbon/actions/time	374	434	40	26	-	-	0:42
part	pane/conversation/reading/column/composer/ribbon/actions/spinner	414	439	32	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/actions/stop	446	434	42	26	-	-	Stop
part	pane/conversation/reading/column/composer/text	24	472	464	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	24	556	464	32	-	ownRoot=true;stage=2	-
part	pane/conversation/reading/column/composer/toolbar/choices	24	556	136	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/model	24	556	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/effort	72	556	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/mode	120	556	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap	160	556	110	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	270	556	128	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/screenshot	270	556	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/cerea	302	556	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/stash	334	556	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/attach	366	556	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	398	556	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	422	556	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	422	556	66	32	-	-	Send
part	pane/conversation/reading/rail	512	0	8	600	-	share=fixed	-
frame	pane	-	Strong	520x400	Arrangement=Alone;Level=Strong	-	Split	form=alone	-
part	pane/conversation	0	0	520	400	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	520	400	Page	margins=tight;ownRoot=true;stage=2	-
part	pane/conversation/reading/column	12	0	488	400	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/requests	12	16	488	194	GroupRelated	-	-
part	pane/conversation/reading/column/requests/permission	12	16	488	194	-	-	Run command outside sandbox?
part	pane/conversation/reading/column/requests/permission/body	29	77	454	60	-	floorHeight=3 lines;height=ranges;share=grows	cargo test -p household-layout \\\n    --features content \\\n    --lib _sheet \\\n    -- --ignored \\\n    --test-threads 1
part	pane/conversation/reading/column/requests/permission/actions	29	161	280	32	-	-	Allow ¶ Deny ¶ Always allow
part	pane/conversation/reading/column/composer	12	222	488	178	-	-	-
part	pane/conversation/reading/column/composer/ribbon	24	234	464	26	-	ownRoot=true;stage=1	-
part	pane/conversation/reading/column/composer/ribbon/counts	24	234	164	26	-	-	-
part	pane/conversation/reading/column/composer/ribbon/counts/files	24	234	49	26	-	-	2 files
part	pane/conversation/reading/column/composer/ribbon/counts/folders	73	234	60	26	-	-	1 folder
part	pane/conversation/reading/column/composer/ribbon/counts/tasks	133	234	55	26	-	-	3 tasks
part	pane/conversation/reading/column/composer/ribbon/step	188	238	98.77	18	-	cut=ellipsis;floor=word;share=shrinks	Reading notes.md
part	pane/conversation/reading/column/composer/ribbon/step/icon	196	239	16	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/status	286.77	238	87.23	18	-	cut=ellipsis;floor=word;share=shrinks	Thinking about the layout
part	pane/conversation/reading/column/composer/ribbon/gap	374	234	0	26	-	share=grows	-
part	pane/conversation/reading/column/composer/ribbon/actions	374	234	114	26	-	share=fixed	-
part	pane/conversation/reading/column/composer/ribbon/actions/time	374	234	40	26	-	-	0:42
part	pane/conversation/reading/column/composer/ribbon/actions/spinner	414	239	32	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/actions/stop	446	234	42	26	-	-	Stop
part	pane/conversation/reading/column/composer/text	24	272	464	72	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	24	356	464	32	-	ownRoot=true;stage=2	-
part	pane/conversation/reading/column/composer/toolbar/choices	24	356	136	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/model	24	356	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/effort	72	356	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/mode	120	356	40	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap	160	356	110	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	270	356	128	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/screenshot	270	356	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/cerea	302	356	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/stash	334	356	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/attach	366	356	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	398	356	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	422	356	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	422	356	66	32	-	-	Send
part	pane/conversation/reading/rail	512	0	8	400	-	share=fixed	-
frame	pane	-	AllPermitted	360x180	Arrangement=Alone;Level=AllPermitted	-	Split	form=alone	-
part	pane/conversation	0	0	360	180	-	floor=conversation;grows=true;share=shrinks	-
part	pane/conversation/reading	0	0	360	180	Page	margins=tight;ownRoot=true;stage=2	-
part	pane/conversation/reading/column	12	0	328	180	-	cap=measure;share=grows	-
part	pane/conversation/reading/column/composer	12	26	328	154	-	-	-
part	pane/conversation/reading/column/composer/ribbon	24	38	304	26	-	ownRoot=true;stage=4	-
part	pane/conversation/reading/column/composer/ribbon/counts	24	38	23	26	-	-	-
part	pane/conversation/reading/column/composer/ribbon/counts/total	24	38	23	26	-	-	6
part	pane/conversation/reading/column/composer/ribbon/gap	47	38	135	26	-	share=grows	-
part	pane/conversation/reading/column/composer/ribbon/actions	182	38	146	26	-	share=fixed	-
part	pane/conversation/reading/column/composer/ribbon/actions/request	182	43	32	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/actions/time	214	38	40	26	-	-	0:42
part	pane/conversation/reading/column/composer/ribbon/actions/spinner	254	43	32	16	-	-	-
part	pane/conversation/reading/column/composer/ribbon/actions/stop	286	38	42	26	-	-	Stop
part	pane/conversation/reading/column/composer/text	24	76	304	48	-	floorHeight=1 line;height=ranges;share=grows	composer/text
part	pane/conversation/reading/column/composer/toolbar	16	136	312	32	-	ownRoot=true;stage=3	-
part	pane/conversation/reading/column/composer/toolbar/choices	16	136	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/choices/menu	16	136	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap	48	136	158	32	-	share=grows	-
part	pane/conversation/reading/column/composer/toolbar/tools	206	136	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/tools/menu	206	136	32	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/gap-send	238	136	24	32	-	-	-
part	pane/conversation/reading/column/composer/toolbar/send	262	136	66	32	-	compacts=never;share=fixed	-
part	pane/conversation/reading/column/composer/toolbar/send/button	262	136	66	32	-	-	Send
part	pane/conversation/reading/rail	352	0	8	180	-	share=fixed	-
