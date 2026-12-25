# 方案：在程序里管理 GitHub 的分支保护

> 对应 `docs/TODO.md` 的“在程序里管理 GitHub 的分支保护”。需求 FR-115 到 FR-119，设计 5.79 到 5.83，ADR-0046 到 0048，错误码末三位 900 到 919。
> 状态：第 4 节的四件事 2026-12-25 都按推荐定了，第 1、2 步写好了，浏览器测试还没有跑，也没有用真的 GitHub 试过。资料核对日期 2026-12-25。

## 1. 结论

1. **能改的只有“规则集”（rulesets），旧的“分支保护”只显示、不改**：GitHub 自己已经提供“转成规则集”，而旧接口每次都要整份替换，它没有列出的选项可能会丢。
2. **先做只看和推送前的提醒（第 1、2 步），再做新建和修改（第 3、4 步）**：前两步不改 GitHub 上的任何东西，风险最小，也最常用。
3. **每次保存前重新读一次，在原文上只改动过的那几项，保存后再读一次核对**；看不全的规则集不让保存，给出网页链接。

进度：

- [x] 所有者定第 4 节的四件事
- [x] 动工前用空的测试仓库试第 7 节没查实的几条
- [x] 第 1 步：只看
- [x] 第 2 步：推送和合并前先说会不会被挡
- [x] 第 3 步：新建保护
- [x] 第 4 步：修改、停用、删除
- [x] 第 5 步：旧保护的出路
- [x] 验收第 3 到 5 步（2026-12-25）：
  - 自动测试：规则库、引擎里和规则有关的几组、接口契约、两套界面的 `rule-changes`、`branch-rules`、`api`。三个系统的 clippy 在搬到新的 `next` 之前跑过，之后只重跑了 Linux 的。
  - 截图：两套界面，深浅色，320、860、1360。
  - 真的 GitHub：两套界面各在公开的测试仓库上点了一遍新建、修改、停用、启用、删除、重新建立，每一步都对得上。结束后那里没有规则集。
  - 点的时候发现：修改时能把规则全部去掉，等于不经确认就取消保护。现在至少要留一条，想取消就停用或删除。
- [ ] 所有者在自己的仓库上点一遍
- [ ] 启用着、但一条规则都没有的规则集，程序里看不到。例：有人在网页上把规则全删了，只留下空壳，这里显示“没有保护”，但看不到那个空壳，也删不掉。改成：列在“现在不生效的规则集”里，标“没有规则”，能删除。GitHub 的列表不给规则的数目，要用 GraphQL 问

两套同时存在时一起生效，所以只显示一套会误导。区别是：

| | 旧的分支保护 | 规则集 |
| --- | --- | --- |
| 同一个分支 | 只有一条生效 | 可以叠加几个，最严的生效 |
| 谁能看 | 完整内容要管理权限 | 能读仓库的人都能看生效的规则 |
| 对管理员 | 默认不管 | 一样管，除非写进例外名单 |
| 暂时关掉 | 只能删除 | 可以停用，内容还在 |

## 2. 现在怎样 / 做完怎样

例子：一个公开仓库 `shop`，一个人维护，想保护 `main`，不让自己手滑强推。

**现在**
- 程序不知道 `main` 受不受保护。要去 GitHub 的“设置”里找，还要先弄懂两套的区别。
- 强推前没有提醒。被 GitHub 拒绝后，只看到“服务器不允许这次推送，例如分支受保护”，不知道是哪条规则。

**做完**
1. 打开 GitHub 页的“分支保护”，看到“`main` 没有保护”，旁边是“保护这个分支”。
2. 点开后已经填好推荐设置：不能强推，不能删除。
3. 点“下一步”，左边是现在，右边是改后：

   | | 现在 | 改后 |
   | --- | --- | --- |
   | 强推 `main` | 可以 | **不可以** |
   | 删除 `main` | 可以 | **不可以** |
   | 直接推送 | 可以 | 可以 |
   | 谁受影响 | | 仓库里的所有人，也包括你 |

4. 点“开始保护”才会发给 GitHub。分支列表里的 `main` 多了一个盾牌标记。
5. 以后要强推时，预演里先写：“会被挡住：`main` 不允许强推，来自规则集‘保护 main’。”

## 3. 步骤

按优先级排，每一步单独能用。每一步都包括：两套界面、三种语言（zh-CN、en、de）、浏览器测试、文档。  
命名：`protection` 已经被“密钥扫描有没有打开”占用（`github/protection.rs`、`/github/protection`）。新功能一律叫 `branch_rules`，不混用。

### 第 1 步：只看（FR-115，5.79，ADR-0046）

- GitHub 页增加一项“分支保护”。先选分支，默认是主分支，列出对它生效的规则，写明来自哪个规则集或组织。
- 规则用平常的话写，例如“合并前要有 1 个人批准”“这些检查要通过：build、test”。停用的规则集也列出来，并标明。
- 旧的分支保护单独一块，写明“旧的方式，请在网页上改”，并给链接。没有权限看全时，写“GitHub 只告诉你这几项”。
- 不认识的规则显示原名：“还有 1 条本程序不认识的规则：`xxx`”，不能悄悄漏掉。
- 分支列表里受保护的带盾牌标记。一次请求 `GET /branches?protected=true` 就够，不逐个分支问。

**怎样算做好**：四种仓库都显示正确：没有保护、只有旧的、只有规则集、两套都有。没有管理权限的账号也能看，并且看不到任何修改按钮。  
**文件**：新建 `domain/branch_rules.rs`（只有规则，不碰 JSON）、`engine/github/rulesets.rs` 和 `classic.rs`、`engine/workspace/branch_rules.rs`、`app/api/branch_rules.rs`，以及 `web/src` 下的 `api/branchRules.ts`、`logic/branchRules.ts`、`features/github/Rules.tsx`。修改 `features/github/GitHubView.tsx`；标记在 `glass/panes/BranchesPane.tsx` 和 `classic/views/BranchesView.tsx`。

### 第 2 步：推送和合并前先说会不会被挡（FR-116，5.80，ADR-0048）

预演的结果里加一段，只有三种说法：

| 说法 | 什么时候 |
| --- | --- |
| **会被挡住** | 本机就能确定：强推、删除、带合并提交、没签名的提交，对上了相应的规则 |
| **可能被挡住** | 要看 GitHub 上的情况：检查有没有通过、签名 GitHub 认不认、不认识的规则 |
| 不显示 | 没有规则，或者都不相关 |

- 要求拉取请求时，写“会被挡住，除非这些提交已经在批准过的拉取请求里”，并给“新建分支”的入口。
- 自己在例外名单里时，写“规则不允许，但你可以例外，这次会放行”。只能在拉取请求里例外的，直接推送仍写“会被挡住”。
- 查的是**实际要推去的仓库**（预演里的 `Target`），不一定是 `origin`。
- 本机合并不会被挡，挡的是之后的推送。预演里就这么写，不说成“不能合并”。
- PR 页的合并按钮显示“被挡住”时，补上是哪条规则。
- 真的被拒绝后，把 GitHub 的原话整理出来：旧保护是 `GH006`，规则集是 `GH013`。`GH013` 也用于“推送里有密钥”，这种不能说成分支保护。
- 最多等 4 秒（沿用 `forecast` 的 `PATIENCE`）。查不到就写“没查到 GitHub 的规则”，不拦推送。

**怎样算做好**：强推受保护的 `main`，预演里点名是哪条规则。拔掉网线，推送窗口照常打开，最多等 4 秒。  
**文件**：`domain/branch_rules.rs`（判断）、`domain/failure.rs`、`workspace/forecast/mod.rs`、`api/forecast.ts`、`features/rehearsal/ForecastView.tsx`、`features/github/Pulls.tsx`；给使用者的技能包 `skills/work-with-owo-git-agent`（预演的提示变了）。

### 第 3 步：新建保护（FR-117，5.81）

- 从分支列表或 GitHub 页进入，先选“推荐设置”，再逐项改。能选的是常用的八项：强推、删除、拉取请求、评审人数、要通过的检查、签名、不要合并提交、讨论都要解决。
- 检查的名称从最近一次运行里选，不用手打。打错一个字，分支就永远合不进去。
- 提交前必须经过“现在 / 改后”。预览和真正发送用**同一个函数**生成内容，和其他预演的规矩一致。
- **会把自己挡在外面的先提醒**：只有一个人却要 1 人评审（自己不能批准自己的）；要求签名，而项目没打开签名；要通过的检查从没运行过。
- 建好后马上再读一次对这个分支生效的规则。没有出现，就说“建好了，但 GitHub 没有让它生效”，并提示可能是套餐的原因。

**怎样算做好**：按第 2 节的例子做一遍，GitHub 只收到一次新建请求，内容和预览一致；在预览里点“取消”，一次都不发。  
**文件**：第 1 步的各个文件，加 `features/github/RuleForm.tsx`（新）、`docs/api/openapi.json`、`docs/API.md`。

### 第 4 步：修改、停用、删除（FR-118，5.82，ADR-0047）

保存的顺序固定：

1. 用户打开时，记下读到的原文的指纹。
2. 点保存时重新读一次。指纹变了就停下，显示新的内容，不覆盖。
3. **在读到的原始 JSON 上只改动过的几项**，其余原样带回。不经过自己的结构再写出去，否则不认识的内容会丢。
4. 发送后再读一次，和预期比较。不一样就明说哪里不一样，并给出“恢复成之前的内容”。

三种情况不让保存，只给网页链接：读不到例外名单（保存可能清掉它）；GraphQL 说还有别的规则，而读到的内容里没有；规则集属于组织。

停用和删除分开。默认推荐“停用”，内容还在，随时能打开。删除的确认框默认停在“取消”，写明影响谁，并先把原文存在本机，可以重新建回来。

**怎样算做好**：规则集里有一条编出来的规则 `future_rule`，改评审人数后，发出去的内容里它一字不差。两个窗口同时改，后保存的那个被拦下。  
**文件**：同上，加 `crates/domain/src/codes/project.rs`、`service.rs`、三份译文。

### 第 5 步：旧保护的出路（FR-119，5.83）

- 旧的规则旁边写“可以在 GitHub 上转成规则集”，打开网页上的那一页。查到的资料里没有转换用的接口，所以不自己做一套。
- 两套都有时，指出重复的部分，例如“不能强推：两边都有，删掉旧的也不会变”。只提示，不代替用户删。

**怎样算做好**：在网页上转换并删掉旧的以后，回到程序刷新，只剩新的规则集。  
**文件**：`domain/branch_rules.rs`（比较两套）、`features/github/Rules.tsx`。

**错误码草案**：`30_900 branch_rules_changed`（别人刚改过）、`30_901 branch_rules_incomplete`（没能读全，不能保存）、`30_902 branch_rules_elsewhere`（属于组织）、`40_900 branch_rules_no_right`（账号或令牌没有权限）、`40_901 branch_rules_plan`（套餐不支持）。

## 4. 已经定下的（2026-12-25，都选推荐的 A）

另外加一条：**凡是写着“去网页”的地方，都直接给能点开的链接**，打开的就是这个仓库里对应的那一页，不让人自己找。例如“在 GitHub 上转成规则集”打开分支保护的设置页，“改例外名单”打开那个规则集自己的页面。没有权限打开时写明要谁来改。链接用 `parts/OutLink.tsx`，地址动工时逐个点开核对。

下面留着当时比较过的选项：

**① 旧的分支保护做到哪一步**  
例子：仓库两年前在网页上设过保护，现在想把评审人数从 1 改成 2。
- A. 只看，改要去网页（**推荐**）。代价：旧仓库要去一次网页；在那里转成规则集后，就能在程序里改了。
- B. 两套都能改。代价：要多写一套读写、预览和测试；旧接口整份替换，“部署到某环境后才能合并”这类选项它根本不列出，保存后可能丢。
- C. 完全不显示旧的。代价：明明受保护却说没有，会误导。

**② 推荐设置默认填什么**  
例子：一个人的项目，平时直接推 `main`。
- A. 只禁止强推和删除（**推荐**）。日常习惯不变，只防手滑。
- B. A 再加“必须走拉取请求，0 人评审”和检查要通过。代价：改一个字也要开分支。
- C. 先问“一个人用，还是几个人一起”，一个人用 A，几个人用 B 再加 1 人评审。代价：多一个问题。

**③ 预演说“会被挡住”时，还让不让推**  
例子：规则刚在网页上取消，而程序这边还是几秒前读到的。
- A. 只提醒，按钮还能点（**推荐**）。判断错了也不误事，最坏是 GitHub 再拒绝一次。
- B. 不给按。代价：判断错一次，就只能去命令行推。

**④ 例外名单能改到什么程度**  
例子：想让机器人账号能直接推 `main`，其他人不行。
- A. 只有一个开关“仓库管理员可以例外”，其他人和机器人只显示、原样保留（**推荐**）。
- B. 能选任意的人、团队和应用。代价：要多读组织的团队和应用，多要权限，还要做搜索；GitHub 给的是编号，要逐个换成名字。

## 5. 风险

| 风险 | 怎么办 |
| --- | --- |
| **把自己挡在外面** | 保存前提醒（第 3 步）。真挡住了也有救：规则挡的是推送和合并，不挡管理员改规则，停用它就行 |
| **管理员以为自己不受限** | 旧的默认不管管理员，规则集默认要管。预览里写明“也包括你” |
| **不认识的选项丢失** | 在原文上改、保存后核对、读不全就不保存（第 4 步） |
| **同时有人在改** | 保存前再读一次。读和写之间仍有很短的空档：GitHub 不支持“没变才写”，靠保存后的核对发现 |
| **没有权限** | 不显示修改按钮。令牌缺权限时写出缺哪一项（GitHub 在响应头里会说），并指出去哪里勾选 |
| **私有仓库是免费套餐** | 官方说不支持。界面在私有仓库上先写明“要付费套餐才生效”，建好后核对一次 |
| **断网** | 显示“连不上 GitHub”和上次读到的时间，修改按钮不能按。推送的预演不受影响 |
| **写了一半断线** | 不自动重发。重新读一次，说清到底有没有生效 |

## 6. 怎么测试（不碰真的 GitHub）

- **规则判断**：`domain/branch_rules.rs` 的单元测试。每种规则配“强推、删除、没签名、有合并提交、普通推送”各一例。
- **引擎**：新文件 `crates/engine/tests/branch_rules.rs`，用现成的 `common/hub.rs` 的 `FakeHub`。它记得收到过什么，正好核对：
  - 改一项，发出去的其余内容和读到的完全一样，包括编出来的 `future_rule` 和没见过的字段。
  - 读到的内容中途变了，一次写入都没有。
  - 没有例外名单、属于组织、403、404、422、断线，各得到对应的错误码。
  - 超过一页的规则都读到；名字带 `/` 的分支地址正确。
- **推送被拒**：`tests/pushing.rs` 用本机仓库的钩子打印 `GH006` 和 `GH013` 的原文。含密钥的 `GH013` 不能归到分支保护。
- **界面**：`e2e/hub.ts` 加规则集的读、建、改、删；新文件 `e2e/branch-rules.spec.ts`，两套界面、三种语言、深浅色、320 到 1360 宽。
- **替身测不出的**：GitHub 真正的行为。写代码前，请所有者用一个空的测试仓库和自己的账号，把第 7 节标着“没查实”的几条试一遍，结果记进 ADR-0047。

## 7. 查到的事实（2026-12-25）

接口版本是 `2026-03-10`，和程序现在固定的一样。

| 事实 | 来源 |
| --- | --- |
| 规则集的接口：列出、读一个、新建、修改（PUT）、删除、历史；另有“某个分支上生效的全部规则”，包括组织的，不包括停用和试运行的 | [规则接口](https://docs.github.com/en/rest/repos/rules) |
| 读规则集和生效的规则：细粒度令牌只要 Metadata（读）；公开仓库不登录也能读。新建、修改、删除和看历史：Administration（写）。例外名单只给能改这个规则集的人看 | [规则接口](https://docs.github.com/en/rest/repos/rules) |
| 旧的分支保护：读完整内容要 Administration（读），改要 Administration（写） | [令牌权限](https://docs.github.com/en/rest/authentication/permissions-required-for-fine-grained-personal-access-tokens) |
| 没有管理权限时，GraphQL 的 `refUpdateRule` 能看到旧保护的一部分 | [GraphQL](https://docs.github.com/en/graphql/reference/git) |
| 免费套餐只有公开仓库能用，两套都一样。私有仓库要 Pro、Team 或 Enterprise Cloud | [规则集](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)、[旧保护](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches) |
| 有管理权限，或有“编辑仓库规则”这个自定义角色的人能改。组织的规则集只有组织所有者能改 | [规则集](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)、[组织规则集](https://docs.github.com/en/organizations/managing-organization-settings/creating-rulesets-for-repositories-in-your-organization) |
| 旧保护默认不管管理员；规则集只放过例外名单里的人 | [旧保护](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)、[规则说明](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets) |
| 令牌缺哪项权限，写在响应头 `X-Accepted-GitHub-Permissions` 里 | [接口排错](https://docs.github.com/en/rest/using-the-rest-api/troubleshooting-the-rest-api) |
| 两套一起生效，取最严的。每个仓库最多 75 个规则集 | [规则集](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets) |
| 旧接口的 PUT 有四项必填，其余不写就用默认值；人和团队的名单整份替换 | [旧保护接口](https://docs.github.com/en/rest/branches/branch-protection) |
| 旧接口没有“部署后才能合并”等选项，GraphQL 里有 | [旧保护接口](https://docs.github.com/en/rest/branches/branch-protection)、[GraphQL](https://docs.github.com/en/graphql/reference/branches) |
| 规则的种类：REST 列出 25 种；GraphQL 列得更多，还有一个 `UNKNOWN`。所以一定会遇到不认识的 | [规则接口](https://docs.github.com/en/rest/repos/rules)、[GraphQL](https://docs.github.com/en/graphql/reference/repos) |
| 改动类的请求不支持“没变才写”（ETag） | [接口用法](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api) |
| 2026-08-11 起，网页上能把旧保护转成规则集，一条可能变成几个。没有找到旧保护的停用日期 | [公告](https://github.blog/changelog/2026-08-11-automatically-migrate-branch-protection-rules-to-repository-rulesets/)、[说明](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/converting-branch-protections-to-rulesets) |
| 拉取请求的作者不能批准自己的 | [评审说明](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/approving-a-pull-request-with-required-reviews) |

**当时没查实、后来试过的**（2026-12-25，在一个公开的空仓库上，结果和用法见 [ADR-0047](../adr/0047-change-rulesets-in-their-own-text.md)）：

- 修改时不写某个字段：顶层的保持不变；`rules` 整份替换，规则里漏写的选项变回默认值。所以改成只发改过的顶层项，而不是一律写全。
- 不认识的规则写回去：422，原来的不动。没有找到 REST 会漏掉的规则；用 GraphQL 的数目核对。
- `gh` 登录的令牌（`repo` 权限）能改规则集。
- 管理员角色的编号是 5。
- `GH013` 和 `GH006` 的原文和已有的解析一致。
- 例外名单里的管理员用合并接口时会自动放行，而且不提醒。

**仍没查实的**：免费套餐的私有仓库上接口返回什么（有用户说能建、但不生效，[讨论](https://github.com/orgs/community/discussions/184363)）；组织的规则集；只有写权限的账号。
