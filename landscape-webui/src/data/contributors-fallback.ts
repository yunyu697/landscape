// GitHub 贡献者名单的内置快照。
// GitHub API 在受限网络、限流或 403 时拿不到数据，关于页只显示一块错误态，
// 读者既看不到人、也不知道去哪看。这里留一份真实快照兜底：
// 数据取自 https://api.github.com/repos/ThisSeanZhang/landscape/contributors
// 抓取日期 2026-12-03，共 11 人，按 contributions 降序。
// 它只在前端请求失败时使用，成功后仍以 GitHub 实时数据为准。

export const CONTRIBUTORS_SNAPSHOT_DATE = "2026-12-03";

export const CONTRIBUTORS_FALLBACK = [
  {
    id: 46880100,
    login: "ThisSeanZhang",
    avatar_url: "https://avatars.githubusercontent.com/u/46880100?v=4",
    html_url: "https://github.com/ThisSeanZhang",
    contributions: 1698,
  },
  {
    id: 46866207,
    login: "Cloud370",
    avatar_url: "https://avatars.githubusercontent.com/u/46866207?v=4",
    html_url: "https://github.com/Cloud370",
    contributions: 18,
  },
  {
    id: 87741985,
    login: "Hotinosin",
    avatar_url: "https://avatars.githubusercontent.com/u/87741985?v=4",
    html_url: "https://github.com/Hotinosin",
    contributions: 7,
  },
  {
    id: 107156889,
    login: "Hi-Jiajun",
    avatar_url: "https://avatars.githubusercontent.com/u/107156889?v=4",
    html_url: "https://github.com/Hi-Jiajun",
    contributions: 6,
  },
  {
    id: 52142762,
    login: "SakuraPuare",
    avatar_url: "https://avatars.githubusercontent.com/u/52142762?v=4",
    html_url: "https://github.com/SakuraPuare",
    contributions: 4,
  },
  {
    id: 47803195,
    login: "Allegorii",
    avatar_url: "https://avatars.githubusercontent.com/u/47803195?v=4",
    html_url: "https://github.com/Allegorii",
    contributions: 2,
  },
  {
    id: 54983536,
    login: "evpeople",
    avatar_url: "https://avatars.githubusercontent.com/u/54983536?v=4",
    html_url: "https://github.com/evpeople",
    contributions: 2,
  },
  {
    id: 84434845,
    login: "adk23333",
    avatar_url: "https://avatars.githubusercontent.com/u/84434845?v=4",
    html_url: "https://github.com/adk23333",
    contributions: 1,
  },
  {
    id: 43849725,
    login: "Tbl0x7D6",
    avatar_url: "https://avatars.githubusercontent.com/u/43849725?v=4",
    html_url: "https://github.com/Tbl0x7D6",
    contributions: 1,
  },
  {
    id: 53249730,
    login: "wintercicada-xyz",
    avatar_url: "https://avatars.githubusercontent.com/u/53249730?v=4",
    html_url: "https://github.com/wintercicada-xyz",
    contributions: 1,
  },
  {
    id: 24326988,
    login: "wojiushixiaobai",
    avatar_url: "https://avatars.githubusercontent.com/u/24326988?v=4",
    html_url: "https://github.com/wojiushixiaobai",
    contributions: 1,
  },
];
