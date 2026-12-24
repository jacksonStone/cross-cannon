//! The Bridge Church 2027 schedule, in local calendar order, Jan 1 through Dec 31.
//! https://www.bridge.tv/_files/ugd/45169d_0033447182d449bca4aabea4b48dee3e.pdf
//! Book names follow Library IDs. Single-chapter books have explicit chapter numbers.
pub(super) const DAYS: [&str; 365] = [
    "Genesis 1–3;Matthew 1;Psalms 1", // Jan 01
    "Genesis 4–6;Matthew 2;Psalms 2", // Jan 02
    "Philippians 1:1–2", // Jan 03
    "Genesis 7–10;Matthew 3;Psalms 3", // Jan 04
    "Genesis 11–13;Matthew 4;Psalms 4", // Jan 05
    "Genesis 14–17;Matthew 5;Psalms 5", // Jan 06
    "Genesis 18–19;Psalms 6", // Jan 07
    "Genesis 20–22;Matthew 6;Psalms 7", // Jan 08
    "Genesis 23–24;Matthew 7;Psalms 8", // Jan 09
    "Philippians 1:3–4", // Jan 10
    "Genesis 25–26;Matthew 8;Psalms 9", // Jan 11
    "Genesis 27–28;Matthew 9;Psalms 10", // Jan 12
    "Genesis 29–30;Psalms 11", // Jan 13
    "Genesis 31–33;Matthew 10;Psalms 12", // Jan 14
    "Genesis 34–35;Matthew 11;Psalms 13", // Jan 15
    "Genesis 36–38;Psalms 14", // Jan 16
    "Philippians 1:5–6", // Jan 17
    "Genesis 39–40;Matthew 12;Psalms 15", // Jan 18
    "Genesis 41–42;Psalms 16", // Jan 19
    "Genesis 43–44;Matthew 13;Psalms 17", // Jan 20
    "Genesis 45–47;Psalms 18", // Jan 21
    "Genesis 48–49;Matthew 14;Psalms 19", // Jan 22
    "Genesis 50;Exodus 1–3;Matthew 15;Psalms 20", // Jan 23
    "Philippians 1:7–8", // Jan 24
    "Exodus 4–5;Matthew 16;Psalms 21", // Jan 25
    "Exodus 6–8;Matthew 17;Psalms 22", // Jan 26
    "Exodus 9–10;Psalms 23", // Jan 27
    "Exodus 11–12;Matthew 18;Psalms 24", // Jan 28
    "Exodus 13–15;Matthew 19;Psalms 25", // Jan 29
    "Exodus 16–17;Matthew 20;Psalms 26", // Jan 30
    "Philippians 1:9–10", // Jan 31
    "Exodus 18–20;Psalms 27", // Feb 01
    "Exodus 21–23;Matthew 21;Psalms 28", // Feb 02
    "Exodus 24–25;Psalms 29", // Feb 03
    "Exodus 26–28;Matthew 22;Psalms 30", // Feb 04
    "Exodus 29;Matthew 23;Psalms 31", // Feb 05
    "Exodus 30–32;Psalms 32", // Feb 06
    "Philippians 1:11–12", // Feb 07
    "Exodus 33–34;Matthew 24;Psalms 33", // Feb 08
    "Exodus 35–36;Psalms 34", // Feb 09
    "Exodus 37–39;Matthew 25;Psalms 35", // Feb 10
    "Exodus 40;Leviticus 1;Psalms 36", // Feb 11
    "Leviticus 2–4;Matthew 26;Psalms 37", // Feb 12
    "Leviticus 5–6;Psalms 38", // Feb 13
    "Philippians 1:13–14", // Feb 14
    "Leviticus 7–9;Matthew 27;Psalms 39", // Feb 15
    "Leviticus 10–11;Psalms 40", // Feb 16
    "Leviticus 12–13;Matthew 28;Psalms 41", // Feb 17
    "Leviticus 14;Mark 1;Psalms 42", // Feb 18
    "Leviticus 15–16;Psalms 43", // Feb 19
    "Leviticus 17–19;Mark 2;Psalms 44", // Feb 20
    "Philippians 1:15–16", // Feb 21
    "Leviticus 20–21;Mark 3;Psalms 45", // Feb 22
    "Leviticus 22–23;Mark 4;Psalms 46", // Feb 23
    "Leviticus 24–25;Psalms 47", // Feb 24
    "Leviticus 26–27;Mark 5;Psalms 48", // Feb 25
    "Numbers 1–2;Mark 6;Psalms 49", // Feb 26
    "Numbers 3;Psalms 50", // Feb 27
    "Philippians 1:17–18", // Feb 28
    "Numbers 4–5;Mark 7;Psalms 51", // Mar 01
    "Numbers 6–7;Psalms 52", // Mar 02
    "Numbers 8–9;Mark 8;Psalms 53", // Mar 03
    "Numbers 10–11;Mark 9;Psalms 54", // Mar 04
    "Numbers 12–14;Psalms 55", // Mar 05
    "Numbers 15;Mark 10;Psalms 56", // Mar 06
    "Philippians 1:19–20", // Mar 07
    "Numbers 16–18;Psalms 57", // Mar 08
    "Numbers 19–20;Mark 11;Psalms 58", // Mar 09
    "Numbers 21–22;Psalms 59", // Mar 10
    "Numbers 23–25;Mark 12;Psalms 60", // Mar 11
    "Numbers 26–27;Mark 13;Psalms 61", // Mar 12
    "Numbers 28–29;Psalms 62", // Mar 13
    "Philippians 1:21–22", // Mar 14
    "Numbers 30–31;Mark 14;Psalms 63", // Mar 15
    "Numbers 32–34;Psalms 64", // Mar 16
    "Numbers 35–36;Mark 15;Psalms 65", // Mar 17
    "Deuteronomy 1–2;Psalms 66", // Mar 18
    "Deuteronomy 3–4;Mark 16;Psalms 67", // Mar 19
    "Deuteronomy 5–6;Luke 1;Psalms 68", // Mar 20
    "Philippians 1:23–24", // Mar 21
    "Deuteronomy 7–8;Psalms 69", // Mar 22
    "Deuteronomy 9–11;Psalms 70", // Mar 23
    "Deuteronomy 12–13;Luke 2;Psalms 71", // Mar 24
    "Deuteronomy 14–16;Luke 3;Psalms 72", // Mar 25
    "Deuteronomy 17–19;Psalms 73", // Mar 26
    "Deuteronomy 20–21;Luke 4;Psalms 74", // Mar 27
    "Philippians 1:25–26", // Mar 28
    "Deuteronomy 22–24;Psalms 75", // Mar 29
    "Deuteronomy 25–27;Luke 5;Psalms 76", // Mar 30
    "Deuteronomy 28;Luke 6;Psalms 77", // Mar 31
    "Deuteronomy 29–30;Psalms 78", // Apr 01
    "Deuteronomy 31–32;Psalms 79", // Apr 02
    "Deuteronomy 33–34;Joshua 1;Luke 7;Psalms 80", // Apr 03
    "Philippians 1:27–28", // Apr 04
    "Joshua 2–4;Psalms 81", // Apr 05
    "Joshua 5–7;Luke 8;Psalms 82", // Apr 06
    "Joshua 8–9;Psalms 83", // Apr 07
    "Joshua 10;Luke 9;Psalms 84", // Apr 08
    "Joshua 11–13;Psalms 85", // Apr 09
    "Joshua 14–17;Luke 10;Psalms 86", // Apr 10
    "Philippians 1:29–30", // Apr 11
    "Joshua 18–19;Psalms 87", // Apr 12
    "Joshua 20–22;Luke 11;Psalms 88", // Apr 13
    "Joshua 23–24;Psalms 89", // Apr 14
    "Judges 1–2;Psalms 90", // Apr 15
    "Judges 3–5;Luke 12;Psalms 91", // Apr 16
    "Judges 6;Psalms 92", // Apr 17
    "Philippians 2:1–2", // Apr 18
    "Judges 7–8;Luke 13;Psalms 93", // Apr 19
    "Judges 9–10;Luke 14;Psalms 94", // Apr 20
    "Judges 11–13;Luke 15;Psalms 95", // Apr 21
    "Judges 14–15;Psalms 96", // Apr 22
    "Judges 16–18;Luke 16;Psalms 97", // Apr 23
    "Judges 19;Luke 17;Psalms 98", // Apr 24
    "Philippians 2:3–4", // Apr 25
    "Judges 20–21;Luke 18;Psalms 99", // Apr 26
    "Ruth 1–4;Psalms 100", // Apr 27
    "1 Samuel 1–2;Luke 19;Psalms 101", // Apr 28
    "1 Samuel 3–5;Psalms 102", // Apr 29
    "1 Samuel 6–8;Luke 20;Psalms 103", // Apr 30
    "1 Samuel 9–11;Luke 21;Psalms 104", // May 01
    "Philippians 2:5–6", // May 02
    "1 Samuel 12–13;Psalms 105", // May 03
    "1 Samuel 14–15;Luke 22;Psalms 106", // May 04
    "1 Samuel 16–17;Psalms 107", // May 05
    "1 Samuel 18–19;Luke 23;Psalms 108", // May 06
    "1 Samuel 20–21;Psalms 109", // May 07
    "1 Samuel 22–23;Luke 24;Psalms 110", // May 08
    "Philippians 2:7–8", // May 09
    "1 Samuel 24–25;Psalms 111", // May 10
    "1 Samuel 26–28;John 1;Psalms 112", // May 11
    "1 Samuel 29–31;John 2;Psalms 113", // May 12
    "2 Samuel 1–2;John 3;Psalms 114", // May 13
    "2 Samuel 3–5;Psalms 115", // May 14
    "2 Samuel 6–8;John 4;Psalms 116", // May 15
    "Philippians 2:9–10", // May 16
    "2 Samuel 9–11;Psalms 117", // May 17
    "2 Samuel 12–13;John 5;Psalms 118", // May 18
    "2 Samuel 14–15;Psalms 119:1–56", // May 19
    "2 Samuel 16–17;John 6;Psalms 120", // May 20
    "2 Samuel 18–19;Psalms 119:57–112;Psalms 121", // May 21
    "2 Samuel 20–21;John 7;Psalms 122", // May 22
    "Philippians 2:11–12", // May 23
    "2 Samuel 22–23;Psalms 119:113–176;Psalms 123", // May 24
    "2 Samuel 24;1 Kings 1;John 8;Psalms 124", // May 25
    "1 Kings 2;Psalms 125", // May 26
    "1 Kings 3–5;John 9;Psalms 126", // May 27
    "1 Kings 6–7;John 10;Psalms 127", // May 28
    "1 Kings 8;Psalms 128", // May 29
    "Philippians 2:13–14", // May 30
    "1 Kings 9;John 11;Psalms 129", // May 31
    "1 Kings 10–11;Psalms 130", // Jun 01
    "1 Kings 12–13;John 12;Psalms 131", // Jun 02
    "1 Kings 14–15;Psalms 132", // Jun 03
    "1 Kings 16–17;John 13;Psalms 133", // Jun 04
    "1 Kings 18–19;John 14;Psalms 134", // Jun 05
    "Philippians 2:15–16", // Jun 06
    "1 Kings 20;John 15;Psalms 135", // Jun 07
    "1 Kings 21–22;Psalms 136", // Jun 08
    "2 Kings 1–3;John 16;Psalms 137", // Jun 09
    "2 Kings 4;John 17;Psalms 138", // Jun 10
    "2 Kings 5–6;John 18;Psalms 139", // Jun 11
    "2 Kings 7–8;Psalms 140", // Jun 12
    "Philippians 2:17–18", // Jun 13
    "2 Kings 9–10;John 19;Psalms 141", // Jun 14
    "2 Kings 11–13;John 20;Psalms 142", // Jun 15
    "2 Kings 14–15;Psalms 143", // Jun 16
    "2 Kings 16–17;John 21;Psalms 144", // Jun 17
    "2 Kings 18;Acts 1;Psalms 145", // Jun 18
    "2 Kings 19–21;Acts 2;Psalms 146", // Jun 19
    "Philippians 2:19–20", // Jun 20
    "2 Kings 22–23;Psalms 147", // Jun 21
    "2 Kings 24–25;Acts 3;Psalms 148", // Jun 22
    "1 Chronicles 1–2;Acts 4;Psalms 149", // Jun 23
    "1 Chronicles 3–5;Psalms 150", // Jun 24
    "1 Chronicles 6–7;Acts 5;Proverbs 1:1–6", // Jun 25
    "1 Chronicles 8–10;Acts 6;Proverbs 1:7–12", // Jun 26
    "Philippians 2:21–22", // Jun 27
    "1 Chronicles 11–12;Acts 7;Proverbs 1:13–18", // Jun 28
    "1 Chronicles 13–16;Proverbs 1:19–23", // Jun 29
    "1 Chronicles 17–19;Acts 8;Proverbs 1:24–28", // Jun 30
    "1 Chronicles 20–22;Proverbs 1:29–33", // Jul 01
    "1 Chronicles 23–25;Acts 9;Proverbs 2:1–6", // Jul 02
    "1 Chronicles 26–28;Proverbs 2:7–12", // Jul 03
    "Philippians 2:23–24", // Jul 04
    "1 Chronicles 29;2 Chronicles 1;Acts 10;Proverbs 2:13–17", // Jul 05
    "2 Chronicles 2–5;Acts 11;Proverbs 2:18–22", // Jul 06
    "2 Chronicles 6;Acts 12;Proverbs 3:1–6", // Jul 07
    "2 Chronicles 7–9;Proverbs 3:7–12", // Jul 08
    "2 Chronicles 10–13;Acts 13;Proverbs 3:13–18", // Jul 09
    "2 Chronicles 14–17;Proverbs 3:19–24", // Jul 10
    "Philippians 2:25–26", // Jul 11
    "2 Chronicles 18–19;Acts 14;Proverbs 3:25–30", // Jul 12
    "2 Chronicles 20–22;Acts 15;Proverbs 3:31–35", // Jul 13
    "2 Chronicles 23–24;Proverbs 4:1–6", // Jul 14
    "2 Chronicles 25–27;Acts 16;Proverbs 4:7–12", // Jul 15
    "2 Chronicles 28–29;Acts 17;Proverbs 4:13–17", // Jul 16
    "2 Chronicles 30–32;Acts 18;Proverbs 4:18–22", // Jul 17
    "Philippians 2:27–28", // Jul 18
    "2 Chronicles 33–34;Proverbs 4:23–27", // Jul 19
    "2 Chronicles 35–36;Acts 19;Proverbs 5:1–6", // Jul 20
    "Ezra 1–3;Acts 20;Proverbs 5:7–12", // Jul 21
    "Ezra 4–5;Proverbs 5:13–18", // Jul 22
    "Ezra 6–8;Acts 21;Proverbs 5:19–23", // Jul 23
    "Ezra 9–10;Proverbs 6:1–6", // Jul 24
    "Philippians 2:29–30", // Jul 25
    "Nehemiah 1–3;Acts 22;Proverbs 6:7–12", // Jul 26
    "Nehemiah 4–6;Acts 23;Proverbs 6:13–18", // Jul 27
    "Nehemiah 7–8;Acts 24;Proverbs 6:19–24", // Jul 28
    "Nehemiah 9–10;Proverbs 6:25–30", // Jul 29
    "Nehemiah 11–12;Acts 25;Proverbs 6:31–35", // Jul 30
    "Nehemiah 13;Esther 1–2;Acts 26;Proverbs 7:1–6", // Jul 31
    "Philippians 3:1", // Aug 01
    "Esther 3–5;Proverbs 7:7–12", // Aug 02
    "Esther 6–8;Acts 27;Proverbs 7:13–17", // Aug 03
    "Esther 9–10;Job 1–3;Acts 28;Proverbs 7:18–22", // Aug 04
    "Job 4–7;Romans 1;Proverbs 7:23–27", // Aug 05
    "Job 8–12;Proverbs 8:1–6", // Aug 06
    "Job 13–17;Romans 2;Proverbs 8:7–12", // Aug 07
    "Philippians 3:2–3", // Aug 08
    "Job 18–21;Romans 3;Proverbs 8:13–18", // Aug 09
    "Job 22–27;Romans 4;Proverbs 8:19–24", // Aug 10
    "Job 28–31;Romans 5;Proverbs 8:25–30", // Aug 11
    "Job 32–35;Romans 6–7;Proverbs 8:31–36", // Aug 12
    "Job 36–39;Proverbs 9:1–6", // Aug 13
    "Job 40–42;Romans 8;Psalms 1–3;Proverbs 9:7–12", // Aug 14
    "Philippians 3:4–5", // Aug 15
    "Psalms 4–11;Romans 9;Proverbs 9:13–18", // Aug 16
    "Psalms 12–18;Romans 10;Proverbs 10:1–6", // Aug 17
    "Psalms 19–25;Romans 11;Proverbs 10:7–12", // Aug 18
    "Psalms 26–32;Romans 12;Proverbs 10:13–17", // Aug 19
    "Psalms 33–37;Romans 13;Proverbs 10:18–22", // Aug 20
    "Psalms 38–43;Romans 14;Proverbs 10:23–27", // Aug 21
    "Philippians 3:6–7", // Aug 22
    "Psalms 44–50;Romans 15;Proverbs 10:28–32", // Aug 23
    "Psalms 51–57;Romans 16;Proverbs 11:1–6", // Aug 24
    "Psalms 58–65;1 Corinthians 1;Proverbs 11:7–11", // Aug 25
    "Psalms 66–70;1 Corinthians 2;Proverbs 11:12–16", // Aug 26
    "Psalms 71–76;1 Corinthians 3;Proverbs 11:17–21", // Aug 27
    "Psalms 77–79;1 Corinthians 4–5;Proverbs 11:22–26", // Aug 28
    "Philippians 3:8–9", // Aug 29
    "Psalms 80–88;1 Corinthians 6;Proverbs 11:27–31", // Aug 30
    "Psalms 89–93;1 Corinthians 7;Proverbs 12:1–6", // Aug 31
    "Psalms 94–102;1 Corinthians 8;Proverbs 12:7–12", // Sep 01
    "Psalms 103–106;1 Corinthians 9;Proverbs 12:13–18", // Sep 02
    "Psalms 107–110;1 Corinthians 10;Proverbs 12:19–23", // Sep 03
    "Psalms 111–118;Proverbs 12:24–28", // Sep 04
    "Philippians 3:10–11", // Sep 05
    "Psalms 119;Proverbs 13:1–5", // Sep 06
    "Psalms 120–135;1 Corinthians 11–12;Proverbs 13:6–10", // Sep 07
    "Psalms 136–142;1 Corinthians 13;Proverbs 13:11–15", // Sep 08
    "Psalms 143–150;1 Corinthians 14;Proverbs 13:16–20", // Sep 09
    "Proverbs 1–5;1 Corinthians 15", // Sep 10
    "Proverbs 6–9", // Sep 11
    "Philippians 3:12–13", // Sep 12
    "Proverbs 10–13;1 Corinthians 16", // Sep 13
    "Proverbs 14–17;2 Corinthians 1", // Sep 14
    "Proverbs 18–21;2 Corinthians 2–3", // Sep 15
    "Proverbs 22–25;2 Corinthians 4", // Sep 16
    "Proverbs 26–29;2 Corinthians 5", // Sep 17
    "Proverbs 30–31;Ecclesiastes 1;2 Corinthians 6–7", // Sep 18
    "Philippians 3:14–15", // Sep 19
    "Ecclesiastes 2–5;2 Corinthians 8;Proverbs 13:21–25", // Sep 20
    "Ecclesiastes 6–9;2 Corinthians 9;Proverbs 14", // Sep 21
    "Ecclesiastes 10–12;Song of Songs 1–3;2 Corinthians 10;Proverbs 15:1–18", // Sep 22
    "Song of Songs 4–8;2 Corinthians 11;Proverbs 15:19–28", // Sep 23
    "Isaiah 1–4;2 Corinthians 12;Proverbs 15:29–33", // Sep 24
    "Isaiah 5–7;2 Corinthians 13;Proverbs 16:1–6", // Sep 25
    "Philippians 3:16–17", // Sep 26
    "Isaiah 8–10;Galatians 1;Proverbs 16:7–12", // Sep 27
    "Isaiah 11–14;Galatians 2;Proverbs 16:13–18", // Sep 28
    "Isaiah 15–19;Galatians 3;Proverbs 16:19–23", // Sep 29
    "Isaiah 20–23;Galatians 4;Proverbs 16:24–28", // Sep 30
    "Isaiah 24–27;Galatians 5–6;Proverbs 16:29–33", // Oct 01
    "Isaiah 28–29;Ephesians 1;Proverbs 17:1–6", // Oct 02
    "Philippians 3:18–19", // Oct 03
    "Isaiah 30–33;Ephesians 2;Proverbs 17:7–12", // Oct 04
    "Isaiah 34–36;Ephesians 3;Proverbs 17:13–18", // Oct 05
    "Isaiah 37–40;Ephesians 4;Proverbs 17:19–23", // Oct 06
    "Isaiah 41–42;Ephesians 5;Proverbs 17:24–28", // Oct 07
    "Isaiah 43–45;Ephesians 6;Proverbs 18:1–6", // Oct 08
    "Isaiah 46–48;Philippians 1;Proverbs 18:7–12", // Oct 09
    "Philippians 3:20–21", // Oct 10
    "Isaiah 49–51;Philippians 2;Proverbs 18:13–18", // Oct 11
    "Isaiah 52–56;Philippians 3;Proverbs 18:19–24", // Oct 12
    "Isaiah 57–59;Philippians 4;Proverbs 19:1–6", // Oct 13
    "Isaiah 60–64;Colossians 1;Proverbs 19:7–12", // Oct 14
    "Isaiah 65–66;Colossians 2;Proverbs 19:13–18", // Oct 15
    "Jeremiah 1–3;Colossians 3–4;Proverbs 19:19–24", // Oct 16
    "Philippians 4:1–2", // Oct 17
    "Jeremiah 4–5;1 Thessalonians 1;Proverbs 19:25–29", // Oct 18
    "Jeremiah 6–7;1 Thessalonians 2–3;Proverbs 20:1–6", // Oct 19
    "Jeremiah 8–10;1 Thessalonians 4;Proverbs 20:7–12", // Oct 20
    "Jeremiah 11–13;1 Thessalonians 5;2 Thessalonians 1;Proverbs 20:13–18", // Oct 21
    "Jeremiah 14–15;2 Thessalonians 2;Proverbs 20:19–24", // Oct 22
    "Jeremiah 16–18;2 Thessalonians 3;1 Timothy 1;Proverbs 20:25–30", // Oct 23
    "Philippians 4:3–4", // Oct 24
    "Jeremiah 19–21;1 Timothy 2–3;Proverbs 21:1–6", // Oct 25
    "Jeremiah 22–24;1 Timothy 4;Proverbs 21:7–11", // Oct 26
    "Jeremiah 25–26;1 Timothy 5;Proverbs 21:12–16", // Oct 27
    "Jeremiah 27–28;1 Timothy 6;2 Timothy 1;Proverbs 21:17–21", // Oct 28
    "Jeremiah 29–31;2 Timothy 2;Proverbs 21:22–26", // Oct 29
    "Jeremiah 32;2 Timothy 3–4;Proverbs 21:27–31", // Oct 30
    "Philippians 4:5–6", // Oct 31
    "Jeremiah 33–34;Titus 1;Proverbs 22:1–6", // Nov 01
    "Jeremiah 35–36;Titus 2–3;Proverbs 22:7–12", // Nov 02
    "Jeremiah 37–39;Philemon 1;Proverbs 22:13–18", // Nov 03
    "Jeremiah 40–42;Hebrews 1–2;Proverbs 22:19–24", // Nov 04
    "Jeremiah 43–44;Hebrews 3;Proverbs 22:25–29", // Nov 05
    "Jeremiah 45–48;Hebrews 4–5;Proverbs 23:1–6", // Nov 06
    "Philippians 4:7–8", // Nov 07
    "Jeremiah 49;Hebrews 6;Proverbs 23:7–12", // Nov 08
    "Jeremiah 50;Hebrews 7;Proverbs 23:13–18", // Nov 09
    "Jeremiah 51–52;Hebrews 8;Proverbs 23:19–24", // Nov 10
    "Lamentations 1–2;Hebrews 9;Proverbs 23:25–30", // Nov 11
    "Lamentations 3–5;Hebrews 10;Proverbs 23:31–35", // Nov 12
    "Ezekiel 1–3;Proverbs 24:1–12", // Nov 13
    "Philippians 4:9–10", // Nov 14
    "Ezekiel 4–6;Hebrews 11;Proverbs 24:13–18", // Nov 15
    "Ezekiel 7–10;Hebrews 12;Proverbs 24:19–24", // Nov 16
    "Ezekiel 11–12;Hebrews 13;Proverbs 24:25–29", // Nov 17
    "Ezekiel 13–15;James 1;Proverbs 24:30–34", // Nov 18
    "Ezekiel 16–17;James 2;Proverbs 25:1–6", // Nov 19
    "Ezekiel 18–19;James 3–4;Proverbs 25:7–12", // Nov 20
    "Philippians 4:11–12", // Nov 21
    "Ezekiel 20–21;James 5;Proverbs 25:13–18", // Nov 22
    "Ezekiel 22–23;1 Peter 1;Proverbs 25:19–23", // Nov 23
    "Ezekiel 24–25;1 Peter 2;Proverbs 25:24–28", // Nov 24
    "Ezekiel 26–27;1 Peter 3;Proverbs 26:1–6", // Nov 25
    "Ezekiel 28–30;1 Peter 4;Proverbs 26:7–10", // Nov 26
    "Ezekiel 31–32;1 Peter 5;2 Peter 1;Proverbs 26:11–13", // Nov 27
    "Philippians 4:13–14", // Nov 28
    "Ezekiel 33–34;2 Peter 2;Proverbs 26:14–15", // Nov 29
    "Ezekiel 35–36;2 Peter 3;Proverbs 26:16–18", // Nov 30
    "Ezekiel 37–40;1 John 1–2;Proverbs 26:19–23", // Dec 01
    "Ezekiel 41–43;1 John 3;Proverbs 26:24–28", // Dec 02
    "Ezekiel 44–45;1 John 4;Proverbs 27:1–6", // Dec 03
    "Ezekiel 46–47;1 John 5;2 John 1;Proverbs 27:7–12", // Dec 04
    "Philippians 4:15–16", // Dec 05
    "Ezekiel 48;Daniel 1;3 John 1;Proverbs 27:13–17", // Dec 06
    "Daniel 2–3;Jude 1;Proverbs 27:18–22", // Dec 07
    "Daniel 4;Revelation 1;Proverbs 27:23–27", // Dec 08
    "Daniel 5–6;Revelation 2;Proverbs 28:1–6", // Dec 09
    "Daniel 7–8;Revelation 3;Proverbs 28:7–12", // Dec 10
    "Daniel 9–10;Revelation 4;Proverbs 28:13–18", // Dec 11
    "Philippians 4:17–18", // Dec 12
    "Daniel 11–12;Hosea 1;Revelation 5–6;Proverbs 28:19–23", // Dec 13
    "Hosea 2–7;Revelation 7;Proverbs 28:24–28", // Dec 14
    "Hosea 8–12;Revelation 8;Proverbs 29:1–6", // Dec 15
    "Hosea 13–14;Joel 1–2;Revelation 9;Proverbs 29:7–12", // Dec 16
    "Joel 3;Amos 1–3;Revelation 10–11;Proverbs 29:13–17", // Dec 17
    "Amos 4–7;Revelation 12;Proverbs 29:18–22", // Dec 18
    "Philippians 4:19–20", // Dec 19
    "Amos 8–9;Obadiah 1;Jonah 1;Revelation 13;Proverbs 29:23–27", // Dec 20
    "Jonah 2–4;Micah 1–2;Revelation 14;Proverbs 30:1–6", // Dec 21
    "Micah 3–7;Revelation 15;Proverbs 30:7–12", // Dec 22
    "Nahum 1–3;Habakkuk 1;Revelation 16;Proverbs 30:13–18", // Dec 23
    "Habakkuk 2–3;Zephaniah 1–2;Revelation 17;Proverbs 30:19–23", // Dec 24
    "Zephaniah 3;Haggai 1;Revelation 18;Proverbs 30:24–28", // Dec 25
    "Philippians 4:21–23", // Dec 26
    "Haggai 2;Zechariah 1–3;Revelation 19;Proverbs 30:29–33", // Dec 27
    "Zechariah 4–7;Revelation 20;Proverbs 31:1–7", // Dec 28
    "Zechariah 8–10;Revelation 21;Proverbs 31:8–13", // Dec 29
    "Zechariah 11–12;Revelation 22;Proverbs 31:14–22", // Dec 30
    "Zechariah 13–14;Malachi 1–4;Proverbs 31:23–31", // Dec 31
];
