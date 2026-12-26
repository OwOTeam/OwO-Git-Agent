//! Turns conversations into findings: one per topic, and one for everything
//! that was left open and not taken up again.

use std::collections::BTreeMap;

use super::kin::Fork;
use super::open::leftovers;
use super::wording::{former_title, headline, says_something, story, wish};
use super::{Ask, Finding, Findings, Origin, Reason, Source, Stage, Talk, shorten, title};
use crate::diff::fingerprint;

pub(super) const TITLE_CHARS: usize = 60;
pub(super) const QUOTE_CHARS: usize = 400;
const MAX_STEPS: usize = 12;

/// What else the rules need to know.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// Open work without news since this time is resting.
    pub resting_before: String,
    /// Time and subject of commits. They show what was done.
    pub commits: Vec<(String, String)>,
}

pub fn find(talks: &[Talk], context: &Context) -> Findings {
    let mut findings = leftovers(talks, context);
    let topics = topics(talks);
    for topic in &topics {
        let (finding, former) = topic_finding(topic, context);
        findings.former.insert(finding.id.clone(), former);
        findings.open.push(finding);
    }
    findings
}

/// Conversations about the same thing carry the same title. Without a title, the
/// first request decides. Two that parted have the same one, too, and stay two:
/// the newer one keeps the others with this title. So does one that the user put
/// back beside a newer one with all of it.
fn topics(talks: &[Talk]) -> Vec<Vec<&Talk>> {
    let mut topics: BTreeMap<String, Vec<&Talk>> = BTreeMap::new();
    for talk in talks {
        let Some(first) = talk.requests.first() else {
            continue;
        };
        let name = title::read(&talk.title).name;
        let key = if name.is_empty() {
            format!("{} {}", first.at, first.text)
        } else {
            name.to_lowercase()
        };
        topics.entry(key).or_default().push(talk);
    }
    let mut all = Vec::new();
    for topic in topics.into_values() {
        let is_left = |talk: &&Talk| {
            let fork = talk.kin.fork.as_ref();
            let is_there = |fork: &Fork| topic.iter().any(|other| other.id == fork.talk);
            talk.kin.part_of.is_some() || fork.is_some_and(is_there)
        };
        let (left, others): (Vec<&Talk>, Vec<&Talk>) = topic.iter().copied().partition(is_left);
        all.extend(left.into_iter().map(|talk| vec![talk]));
        all.push(others);
    }
    all.retain(|topic| !topic.is_empty());
    all
}

/// From the first request, so that neither another title nor a new file gives
/// a conversation another card. One that began with a copy of another one has
/// its first request, too.
fn id_of(topic: &[&Talk], first: &Ask) -> String {
    let mut own = topic.iter().filter(|talk| {
        let mut requests = talk.requests.iter();
        requests.any(|ask| ask.at == first.at && ask.text == first.text)
    });
    let forked = match own.any(|talk| talk.kin.forked_at.is_none()) {
        true => None,
        false => topic
            .iter()
            .filter_map(|talk| talk.kin.forked_at.as_ref())
            .max(),
    };
    let words = match forked {
        Some(at) => format!("fork {} {} {at}", first.at, first.text),
        None => format!("talk {} {}", first.at, first.text),
    };
    fingerprint(words.as_bytes())
}

/// What to show for a conversation, and what version 0.1.0 called it.
fn topic_finding(topic: &[&Talk], context: &Context) -> (Finding, String) {
    let mut talks = topic.to_vec();
    talks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    let latest = talks[0];
    // A mark in an older copy still says more than a guess about the newest.
    let titles: Vec<_> = talks.iter().map(|talk| title::read(&talk.title)).collect();
    let marked = titles.iter().find(|title| title.state.is_some());
    let (stage, reason) = marked
        .and_then(|title| title.state)
        .unwrap_or_else(|| guess(latest, context));
    let marks = marked.unwrap_or(&titles[0]);
    let open_steps = if matches!(stage, Stage::Done | Stage::Dropped) {
        Vec::new()
    } else {
        open_steps(latest)
    };
    let requests = || talks.iter().flat_map(|talk| &talk.requests);
    let first = requests().min_by(|a, b| a.at.cmp(&b.at));
    let first = first.cloned().unwrap_or_default();
    let mut own: Vec<&Ask> = talks.iter().flat_map(|talk| talk.own_requests()).collect();
    own.sort_by(|a, b| a.at.cmp(&b.at));
    let begins = own.first().copied().unwrap_or(&first);
    let name = match titles[0].name {
        "" => wanted(&own),
        name => Some(name.to_owned()),
    };
    let former = former_title(titles[0].name, &begins.text);
    let title = headline(&name.unwrap_or_else(|| former.clone()));
    let finding = Finding {
        id: id_of(topic, &first),
        note: story(&title, begins, &latest.requests),
        title,
        stage,
        origin: Origin::Talk,
        reason: Some(reason),
        labels: marks.labels.clone(),
        weight: marks.weight,
        open_steps,
        sources: talks
            .iter()
            .map(|talk| source(talk, &talk.updated_at, talk.opening()))
            .collect(),
        file: None,
        seen: None,
        unsorted: false,
        finished: Vec::new(),
        at: latest.updated_at.clone(),
    };
    (finding, former)
}

/// What the user wants first. "Hello" comes before that.
fn wanted(own: &[&Ask]) -> Option<String> {
    let mut wishes = own.iter().map(|ask| wish(&ask.text));
    wishes.find(|wish| says_something(wish))
}

impl Talk {
    /// What it is called. Codex gives no titles, so then it is what the user
    /// wants, like the title of its card.
    pub fn name(&self) -> String {
        let title = shorten(&self.title, TITLE_CHARS);
        if !title::read(&title).name.is_empty() {
            return title;
        }
        let own: Vec<&Ask> = self.own_requests().collect();
        headline(&wanted(&own).unwrap_or_else(|| shorten(self.opening(), TITLE_CHARS)))
    }
}

/// Without a mark, the task list and the end of the conversation decide.
fn guess(talk: &Talk, context: &Context) -> (Stage, Reason) {
    let answered = talk
        .requests
        .last()
        .is_some_and(|last| !last.reply.is_empty());
    let left = !open_steps(talk).is_empty();
    if answered && !left {
        return (Stage::Done, Reason::Answered);
    }
    if talk.updated_at < context.resting_before {
        return (Stage::Planned, Reason::Resting);
    }
    let reason = if answered {
        Reason::StepsLeft
    } else {
        Reason::Unanswered
    };
    (Stage::Doing, reason)
}

/// Open steps of the last task list.
fn open_steps(talk: &Talk) -> Vec<String> {
    let last = talk.requests.iter().rev().find(|ask| !ask.steps.is_empty());
    let steps = last.map(|ask| ask.steps.as_slice()).unwrap_or_default();
    steps
        .iter()
        .filter(|step| !step.done)
        .take(MAX_STEPS)
        .map(|step| step.text.clone())
        .collect()
}

pub(super) fn source(talk: &Talk, at: &str, quote: &str) -> Source {
    Source {
        agent: talk.agent,
        talk: talk.id.clone(),
        title: shorten(&talk.title, TITLE_CHARS),
        at: at.to_owned(),
        quote: shorten(quote, QUOTE_CHARS),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Agent, Course, Kin, Offer, Step};
    use super::*;

    fn ask(at: &str, text: &str, reply: &str) -> Ask {
        Ask {
            at: format!("2026-12-{at}T10:00:00Z"),
            text: text.to_owned(),
            reply: reply.to_owned(),
            steps: Vec::new(),
            summary: false,
        }
    }

    fn talk(id: &str, title: &str, requests: Vec<Ask>) -> Talk {
        Talk {
            agent: Agent::Claude,
            model: String::new(),
            id: id.to_owned(),
            title: title.to_owned(),
            updated_at: requests.last().unwrap_or(&ask("01", "", "")).at.clone(),
            requests,
            course: Course::default(),
            kin: Kin::default(),
            offers: Vec::new(),
        }
    }

    fn context() -> Context {
        Context {
            resting_before: "2026-12-20T00:00:00Z".to_owned(),
            commits: Vec::new(),
        }
    }

    fn only(findings: &[Finding], origin: Origin) -> Vec<(&str, Stage, Reason)> {
        let fits = findings.iter().filter(|finding| finding.origin == origin);
        fits.filter_map(|finding| Some((finding.title.as_str(), finding.stage, finding.reason?)))
            .collect()
    }

    #[test]
    fn copies_of_a_conversation_are_one_topic_and_the_mark_wins() {
        let first = ask("10", "分析项目", "好了");
        let talks = [
            talk("a", "项目分析", vec![first.clone()]),
            talk("b", "[done] 项目分析", vec![first, ask("11", "再看看", "")]),
        ];
        let findings = find(&talks, &context()).open;
        assert_eq!(
            only(&findings, Origin::Talk),
            [("项目分析", Stage::Done, Reason::Marked)]
        );
        assert_eq!(findings[0].sources.len(), 2);
        // Another title, but the same card.
        let renamed = [talk(
            "a",
            "[WIP] 改名了",
            vec![talks[0].requests[0].clone()],
        )];
        assert_eq!(find(&renamed, &context()).open[0].id, findings[0].id);
    }

    #[test]
    fn without_a_mark_the_task_list_and_the_end_decide() {
        let mut open = ask("21", "加导出", "做了一半");
        open.steps = [("写接口", true), ("写界面", false)]
            .map(|(text, done)| Step {
                text: text.to_owned(),
                done,
            })
            .to_vec();
        let mut old = open.clone();
        old.at = "2026-12-02T10:00:00Z".to_owned();
        for (requests, stage, reason) in [
            (
                vec![ask("21", "问一下", "回答")],
                Stage::Done,
                Reason::Answered,
            ),
            (
                vec![ask("21", "问一下", "")],
                Stage::Doing,
                Reason::Unanswered,
            ),
            (vec![open], Stage::Doing, Reason::StepsLeft),
            (vec![old], Stage::Planned, Reason::Resting),
        ] {
            let findings = find(&[talk("a", "", requests)], &context()).open;
            let found = only(&findings, Origin::Talk)[0];
            assert_eq!((found.1, found.2), (stage, reason));
            assert_eq!(
                findings[0].open_steps.is_empty(),
                stage == Stage::Done || reason == Reason::Unanswered
            );
        }
    }

    #[test]
    fn a_summary_of_the_agent_is_not_what_the_user_said() {
        let summary = |text: &str| Ask {
            summary: true,
            ..ask("10", text, REPLY)
        };
        // It puts something off and repeats what is open.
        let text = "接着上次的对话。以后再做深色模式的图标。\n登录页布局需要重新设计";
        let talks = [talk("a", "", vec![summary(text), ask("12", "改样式", "")])];
        let findings = find(&talks, &context()).open;
        let titles: Vec<_> = findings.iter().map(|found| found.title.as_str()).collect();
        assert_eq!(
            titles,
            ["登录页布局需要重新设计", "启动页动画拖慢低端设备", "改样式"]
        );
        assert_eq!(findings[2].sources[0].quote, "改样式");
        // The card stays the same one as before, or changes by the user are lost.
        let before = find(&[talk("a", "", vec![ask("10", text, REPLY)])], &context()).open;
        assert_eq!(before.last().unwrap().id, findings[2].id);
    }

    const REPLY: &str =
        "好了。\n\n还没做的：\n- 登录页布局需要重新设计\n- 启动页动画拖慢低端设备\n";

    #[test]
    fn a_leftover_disappears_once_it_is_taken_up() {
        let open = |more: Vec<Ask>| {
            let requests = [vec![ask("10", "改样式", REPLY)], more].concat();
            let findings = find(&[talk("a", "[done] 样式", requests)], &context()).open;
            let found = findings
                .iter()
                .filter(|finding| finding.origin == Origin::Leftover);
            found
                .map(|finding| finding.title.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            open(vec![]),
            ["登录页布局需要重新设计", "启动页动画拖慢低端设备"]
        );
        assert!(open(vec![ask("11", "都做了吧", "")]).is_empty());
        assert_eq!(
            open(vec![ask(
                "11",
                "> - 登录页布局需要重新设计\n\n这个怎么弄，说说你的想法和理由",
                ""
            )]),
            ["启动页动画拖慢低端设备"]
        );
        assert_eq!(
            open(vec![ask("11", "请把登录页布局重新设计一下", "")]),
            ["启动页动画拖慢低端设备"]
        );
        assert_eq!(open(vec![ask("11", "发新版本", "")]).len(), 2);
    }

    #[test]
    fn commits_and_other_conversations_take_up_leftovers_too() {
        let mut first = talk("a", "[done] 样式", vec![ask("10", "改样式", REPLY)]);
        first.offers.push(Offer {
            at: "2026-12-10T11:00:00Z".to_owned(),
            title: "修复断开后的模型生成".to_owned(),
            note: String::new(),
        });
        let second = talk(
            "b",
            "修复断开后的模型生成",
            vec![ask("12", "Background: …", "")],
        );
        let mut context = context();
        context.commits.push((
            "2026-12-13T10:00:00Z".to_owned(),
            "perf: 启动页动画不再拖慢低端设备".to_owned(),
        ));
        let findings = find(&[first, second], &context).open;
        assert_eq!(
            only(&findings, Origin::Leftover),
            [("登录页布局需要重新设计", Stage::Idea, Reason::Mentioned)]
        );
    }

    #[test]
    fn what_the_user_puts_off_becomes_an_idea() {
        let talks = [talk(
            "a",
            "[done] 登录",
            vec![ask("10", "先修登录，导出功能以后再做。", "好")],
        )];
        assert_eq!(
            only(&find(&talks, &context()).open, Origin::Leftover),
            [("先修登录，导出功能以后再做", Stage::Idea, Reason::Postponed)]
        );
    }
}
