//! Bots as Kubernetes resources (docs/BOTS.md): the `Bot` CRD (rsarmy.dev/v1) is the roster's desired state, and a
//! group process is its controller. This module lists the Bots of the process's groups (spec: job, paused), and writes
//! each bot's status back: on a change of phase, task or incident only, at most every `STATUS_MIN` per bot.
//!
//! **Safety:** the client is built for context `rsarmy` explicitly (or from the in-cluster config inside a pod). It
//! never uses the kubeconfig's current context: that's the user's MTG cluster (`minikube`).
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use kube::api::{Api, ListParams, Patch, PatchParams};
use kube::{Client, Config, CustomResource};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::army::{Job, Shared};
use crate::oath;

/// the only kube context this code may use (the current context is the user's MTG cluster)
pub const CONTEXT: &str = "rsarmy";
pub const NAMESPACE: &str = "rsarmy";
/// a bot's status is written at most this often, and only on a change
pub const STATUS_MIN: Duration = Duration::from_secs(30);
/// status patches per round (the round is 5 s): the API server and etcd stay calm (~490 bots)
pub const PATCHES_PER_ROUND: usize = 25;

#[derive(CustomResource, Deserialize, Serialize, Clone, Debug, Default, JsonSchema)]
#[kube(group = "rsarmy.dev", version = "v1", kind = "Bot", namespaced, status = "BotStatus")]
pub struct BotSpec {
    pub account: String,
    pub job: String,
    pub group: String,
    #[serde(default)] pub site: Option<String>,
    #[serde(default)] pub stage: u8,
    #[serde(default)] pub paused: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, JsonSchema, PartialEq)]
/// Every field serializes, a None as an explicit null: the writer sends the whole status as a JSON merge patch, and a
/// merge patch removes only the keys it names with null. With `skip_serializing_if` a cleared task, lastError or
/// lastIncident stayed on the apiserver for good (audit 2026-11-28 F8).
#[serde(rename_all = "camelCase")]
pub struct BotStatus {
    pub owner: Option<String>,
    pub sha: Option<String>,
    pub phase: Option<String>,
    /// the job it is actually running (the fleet re-jobs bots by itself; spec.job is what a person last asked for)
    pub job: Option<String>,
    pub task: Option<String>,
    pub state: Option<String>,
    pub since: Option<String>,
    pub updated: Option<String>,
    pub idle_seconds: Option<u64>,
    pub hp: Option<Vec<u8>>,
    pub position: Option<Vec<i32>>,
    pub fails: Option<u64>,
    pub last_error: Option<String>,
    pub last_incident: Option<Incident>,
    /// toll items held (works.yaml items by name → bank + pack, notes and unnoted summed) as of the bot's last open bank
    /// (toll::bank_view): the steward planner's stock (bots/tools/steward.py). Left out of the patch until a bank was seen,
    /// so a restart doesn't null the last known counts.
    pub bank: Option<std::collections::BTreeMap<String, u64>>,
}
#[derive(Deserialize, Serialize, Clone, Debug, Default, JsonSchema, PartialEq)]
pub struct Incident { pub class: String, pub at: String, pub detail: String }

/// The kubeconfig options: always context `rsarmy`, never the current one.
pub fn kubeconfig_options() -> kube::config::KubeConfigOptions {
    kube::config::KubeConfigOptions { context: Some(CONTEXT.to_string()), cluster: None, user: None }
}

/// A client for the rsarmy cluster: in-cluster inside a pod, else the user's kubeconfig at context `rsarmy`.
pub async fn client() -> Result<Client> {
    // rustls can't pick between the crypto providers its dependents enable: name one (a panic killed the controller task)
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut cfg = if std::env::var("KUBERNETES_SERVICE_HOST").is_ok() {
        Config::incluster().context("in-cluster kube config")?
    } else {
        Config::from_kubeconfig(&kubeconfig_options()).await.with_context(|| format!("kubeconfig context {CONTEXT}"))?
    };
    cfg.default_namespace = NAMESPACE.to_string();
    Client::try_from(cfg).context("kube client")
}

/// who runs the bots: the pod's name inside the cluster (swarm-0), else "host"
pub fn owner() -> String {
    if std::env::var("KUBERNETES_SERVICE_HOST").is_ok() { std::env::var("HOSTNAME").unwrap_or_else(|_| "pod".into()) } else { "host".into() }
}

/// Is our own pod being deleted (deletionTimestamp set)? None outside a pod or when the API can't say. A SIGTERM
/// without a deletion is a container restart (a deploy: `kubectl set image` on the pod): hand the sessions to the
/// keeper instead of logging out (keeper.rs).
pub async fn pod_deleting() -> Option<bool> {
    if std::env::var("KUBERNETES_SERVICE_HOST").is_err() { return None; }
    let name = std::env::var("HOSTNAME").ok()?;
    let c = client().await.ok()?;
    let pods: Api<k8s_openapi::api::core::v1::Pod> = Api::namespaced(c, NAMESPACE);
    let p = tokio::time::timeout(Duration::from_secs(5), pods.get(&name)).await.ok()?.ok()?;
    Some(p.metadata.deletion_timestamp.is_some())
}

pub fn api(c: &Client) -> Api<Bot> { Api::namespaced(c.clone(), NAMESPACE) }

/// The label selector for a process's groups.
pub fn selector(groups: &[String]) -> String { format!("rsarmy.dev/group in ({})", groups.join(",")) }

/// The Bots of these groups, keyed by account.
pub async fn list(c: &Client, groups: &[String]) -> Result<HashMap<String, Bot>> {
    let bots = api(c).list(&ListParams::default().labels(&selector(groups))).await.context("list bots")?;
    Ok(bots.items.into_iter().map(|b| (b.spec.account.clone(), b)).collect())
}

pub fn job_of(s: &str) -> Option<Job> { serde_json::from_value(serde_json::Value::String(s.to_string())).ok() }

fn rfc3339(epoch: u64) -> String {
    // UTC, seconds (no chrono dependency)
    let (d, s) = (epoch / 86400, epoch % 86400);
    let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
    // civil from days (Howard Hinnant)
    let z = d as i64 + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let dd = doy - (153 * mp + 2) / 5 + 1; let mm = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y + (mm <= 2) as i64, mm, dd, h, m, sec)
}

/// The status summary for one bot from its live record (and its triage incident, if any). `updated` is left out:
/// the writer sets it, so it doesn't count as a change.
pub fn summary(l: &crate::army::Live, job: Job, paused: bool, incident: Option<&Incident>, owner: &str) -> BotStatus {
    let now = crate::army::epoch();
    let idle = if l.progress > 0 { now.saturating_sub(l.progress) } else { 0 };
    let phase = if paused { "Paused" } else if !l.online { "Offline" } else if l.state.starts_with("HELP") { "Stuck" }
        else if idle > 1200 { "Idle" } else { "Busy" };
    BotStatus {
        owner: Some(owner.to_string()), sha: Some(crate::locks::SHA.to_string()), phase: Some(phase.into()), job: Some(format!("{job:?}")),
        task: (!l.task.is_empty()).then(|| l.task.clone()),
        state: Some(l.state.chars().take(80).collect()),
        since: (l.since > 0).then(|| rfc3339(l.since)),
        updated: None, idle_seconds: None, hp: None, position: None, fails: None, last_error: None,
        last_incident: incident.cloned(),
        bank: l.bank.as_ref().map(|b| b.iter().map(|(k, n)| (k.clone(), *n as u64)).collect()),
    }
}
/// a bank count as the write key sees it: 2 significant figures, so a gatherer's every deposit is no new write (no patch churn;
/// the exact counts ride along with the next write)
pub fn coarse(n: u64) -> u64 { let mut m = 1; while n / m >= 100 { m *= 10; } n / m * m }
fn bank_key(s: &BotStatus) -> Vec<(String, u64)> { s.bank.iter().flatten().map(|(k, n)| (k.clone(), coarse(*n))).collect() }

/// The bits of a summary that, when they change, justify a write (not the ever-changing numbers).
type Key = (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Vec<(String, u64)>);
fn key(s: &BotStatus) -> Key {
    (s.phase.clone(), s.task.clone(), s.last_incident.as_ref().map(|i| i.class.clone()), s.owner.clone(), s.job.clone(), bank_key(s))
}
/// the status merge patch: every field (a None clears it), except a bank never seen, which keeps the stored one
pub fn status_patch(st: &BotStatus) -> serde_json::Value {
    let mut patch = serde_json::json!({ "status": st });
    if st.bank.is_none() { if let Some(o) = patch["status"].as_object_mut() { o.remove("bank"); } }
    // a MERGE patch keeps every key it does not name: an item that fell to zero (so left the view) stayed in the stored bank for ever, and the
    // steward planned from stock that was gone (Tuff's 300 big bones, Ada Slate's 405 earth runes, Gwen Miller's dragon bone: 73 empty errands,
    // 2026-12-02). Every item the view can show and this one lacks is nulled, which deletes it.
    if let Some(b) = &st.bank {
        let mut m: serde_json::Map<String, serde_json::Value> = crate::architect::ITEMS.iter().map(|(n, _, _)| *n).chain(crate::toll::VIEW_EXTRA.iter().map(|(n, _, _)| *n))
            .map(|n| (n.to_string(), serde_json::Value::Null)).collect();
        for (k, n) in b { m.insert(k.clone(), (*n).into()); }
        patch["status"]["bank"] = serde_json::Value::Object(m);
    }
    patch
}

/// a triage run older than this is not current: its incidents are dropped (and the bots' lastIncident clears)
pub const INCIDENT_MAX_AGE_S: u64 = 1800;

/// incidents per bot from this pod's last triage run (.tui/triage.json, written each minute by the pod's feed sidecar)
fn incidents(path: &str) -> HashMap<String, Incident> {
    let Ok(t) = std::fs::read_to_string(path) else { return HashMap::new() };
    incidents_from(&t, crate::army::epoch())
}

/// The incidents of one triage.json, as of `now`. A run with no time, older than INCIDENT_MAX_AGE_S or from the
/// future is stale: none (swarm-rc and swarm-wood had no feed and showed 2026-11-20's incidents as current for a week,
/// audit 2026-11-28 F8).
fn incidents_from(text: &str, now: u64) -> HashMap<String, Incident> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return HashMap::new() };
    let t = v["t"].as_u64().unwrap_or(0);
    if t == 0 || now.saturating_sub(t) > INCIDENT_MAX_AGE_S || t > now + 300 { return HashMap::new(); }
    let at = rfc3339(t);
    let mut out = HashMap::new();
    for c in v["clusters"].as_array().into_iter().flatten() {
        for b in c["bots"].as_array().into_iter().flatten().filter_map(|b| b.as_str()) {
            out.entry(b.to_string()).or_insert_with(|| Incident {
                class: c["class"].as_str().unwrap_or("").into(), at: at.clone(),
                detail: format!("#{} {} @ {}: {}", c["rank"], c["job"].as_str().unwrap_or(""), c["place"].as_str().unwrap_or(""),
                    c["detail"].as_str().unwrap_or("").chars().take(120).collect::<String>()),
            });
        }
    }
    out
}

/// The controller loop: every 10 s the Bots of `groups` set `Shared.kube` (paused, jobs); every 5 s the changed
/// statuses are written back (throttled). Errors are logged and retried; the army runs on without kube.
pub fn spawn(sh: Arc<Mutex<Shared>>, groups: Vec<String>, owner: String, triage_path: String) {
    tokio::spawn(async move {
        let c = loop {
            match client().await {
                Ok(c) => break c,
                Err(e) => { eprintln!("[rcarmy] kube: no client ({e:#}); retrying in 30 s"); tokio::time::sleep(Duration::from_secs(30)).await; }
            }
        };
        let api = api(&c);
        let mut written: HashMap<String, (Instant, Key)> = HashMap::new();
        let mut last_list = Instant::now() - Duration::from_secs(60);
        let mut names: HashMap<String, String> = HashMap::new(); // account → Bot name
        loop {
            if last_list.elapsed() >= Duration::from_secs(10) {
                last_list = Instant::now();
                // every group's Bots: ours drive paused/job/status; the others' accounts are foreign (never logged in here)
                let all = ["rc", "fleet", "steels", "supply", "wood", "architect"].map(String::from).to_vec();
                match list(&c, &all).await {
                    Ok(every) => {
                        let mut s = sh.lock();
                        let first = s.kube.is_none();
                        let k = s.kube.get_or_insert_with(|| KubeView { groups: groups.clone(), ..Default::default() });
                        k.group_of = every.iter().map(|(a, b)| (a.clone(), b.spec.group.clone())).collect();
                        let mine: HashSet<String> = k.groups.iter().cloned().collect();
                        k.foreign = every.iter().filter(|(_, b)| !mine.contains(&b.spec.group)).map(|(a, _)| a.clone()).collect();
                        let bots: HashMap<String, Bot> = every.into_iter().filter(|(_, b)| mine.contains(&b.spec.group)).collect();
                        k.paused = bots.values().filter(|b| b.spec.paused).map(|b| b.spec.account.clone()).collect();
                        k.jobs = bots.values().filter_map(|b| job_of(&b.spec.job).map(|j| (b.spec.account.clone(), j))).collect();
                        // edge-triggered: what the spec said when we started is not an order (the fleet re-jobs bots by
                        // itself; level-triggered, the controller flipped Eli Delver Fisher↔Cook every few seconds)
                        if first { k.seen = k.jobs.clone(); }
                        k.accounts = bots.keys().cloned().collect();
                        // factions (oath.rs): a shun this process made holds until the relist shows its labels gone
                        let label = |b: &Bot, l: &str| b.metadata.labels.as_ref().and_then(|m| m.get(l)).cloned();
                        k.shunned.retain(|a| bots.get(a).is_some_and(|b| label(b, oath::LABEL_FACTION).as_deref() == Some(oath::FACTION)
                            || label(b, oath::LABEL_OATH).is_some()));
                        k.faction = bots.iter().filter_map(|(a, b)| label(b, oath::LABEL_FACTION).map(|f| (a.clone(), f))).collect();
                        k.unbanked = bots.iter().filter(|(a, b)| !k.shunned.contains(*a) && label(b, oath::LABEL_FACTION).as_deref() == Some(oath::FACTION))
                            .map(|(a, _)| a.clone()).collect();
                        k.sworn = bots.iter().filter(|(a, b)| !k.shunned.contains(*a) && label(b, oath::LABEL_OATH).as_deref() == Some(oath::FACTION))
                            .map(|(a, _)| a.clone()).collect();
                        // recruits (a Bot made for an account this process has never run, annotated rsarmy.dev/recruit):
                        // rcarmy's control poll adds them to the roster. Unannotated Bots stay as before, roster-only.
                        k.recruits = bots.values().filter(|b| b.metadata.annotations.as_ref().is_some_and(|a| a.contains_key(RECRUIT)))
                            .filter_map(|b| Some(Recruit { account: b.spec.account.clone(), job: job_of(&b.spec.job)?, site: b.spec.site.clone(), stage: b.spec.stage }))
                            .collect();
                        let npaused = k.paused.len();
                        names = bots.iter().map(|(a, b)| (a.clone(), b.metadata.name.clone().unwrap_or_default())).collect();
                        let (gs, nforeign) = (k.groups.clone(), k.foreign.len());
                        if first { s.event(format!("kube: controller for groups {gs:?}: {} Bots ({npaused} paused), {nforeign} foreign (other groups: never logged in here), owner {owner}", bots.len())); }
                    }
                    Err(e) => eprintln!("[rcarmy] kube: {e:#}"),
                }
            }
            // shuns (oath.rs): the labels dropped on the Bot, the reason kept in an annotation
            let shun: Vec<(String, String)> = { let mut s = sh.lock(); s.kube.as_mut().map(|k| std::mem::take(&mut k.shun)).unwrap_or_default() };
            for (acct, why) in shun {
                let Some(name) = names.get(&acct) else { continue };
                let p = oath::shun_patch(&why, &rfc3339(crate::army::epoch()));
                if let Err(e) = api.patch(name, &PatchParams::default(), &Patch::Merge(&p)).await {
                    eprintln!("[rcarmy] kube: shun {name}: {e}");
                    let mut s = sh.lock();
                    s.event(format!("{acct}: kube: shun patch failed ({e}); retrying"));
                    if let Some(k) = s.kube.as_mut() { k.shun.push((acct, why)); }
                    break;
                }
            }
            // status: the changed ones first, throttled
            let inc = incidents(&triage_path);
            let todo: Vec<(String, BotStatus)> = {
                let s = sh.lock();
                s.roster.iter().filter(|m| !m.retired && names.contains_key(&m.name)).filter_map(|m| {
                    let l = s.live.get(&m.name)?;
                    let paused = s.paused.contains(&m.name);
                    let st = summary(l, m.job, paused, inc.get(&m.name), &owner);
                    let k = key(&st);
                    let due = written.get(&m.name).is_none_or(|(t, k0)| *k0 != k && t.elapsed() >= STATUS_MIN);
                    due.then(|| (m.name.clone(), st))
                }).take(PATCHES_PER_ROUND).collect()
            };
            for (acct, mut st) in todo {
                let Some(name) = names.get(&acct) else { continue };
                let l = { let s = sh.lock(); s.live.get(&acct).cloned() };
                if let Some(l) = l {
                    let now = crate::army::epoch();
                    st.updated = Some(rfc3339(now));
                    st.idle_seconds = Some(if l.progress > 0 { now.saturating_sub(l.progress) } else { 0 });
                    st.hp = Some(vec![l.hp.0, l.hp.1]);
                    st.position = l.pos.map(|(x, z, lv)| vec![x, z, lv as i32]);
                    st.fails = Some(l.fails);
                    st.last_error = (!l.last_error.is_empty()).then(|| l.last_error.chars().take(160).collect());
                }
                let k = key(&st);
                let patch = status_patch(&st);
                match api.patch_status(name, &PatchParams::default(), &Patch::Merge(&patch)).await {
                    Ok(_) => { written.insert(acct, (Instant::now(), k)); }
                    Err(e) => { eprintln!("[rcarmy] kube: status {name}: {e}"); break; }
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

/// what the Bots say, for this process's groups (None until the first list)
#[derive(Default, Debug)]
pub struct KubeView {
    pub paused: HashSet<String>,
    pub jobs: HashMap<String, Job>,
    /// every account with a Bot in our groups
    pub accounts: HashSet<String>,
    /// spec.job as last acted on: a job is applied only when the spec changes (a person edited it)
    pub seen: HashMap<String, Job>,
    /// the groups this process runs (from --groups / "kube_groups"; the control file's "groups" changes it live)
    pub groups: Vec<String>,
    /// every Bot's group, by account
    pub group_of: HashMap<String, String>,
    /// accounts whose Bot is in another group: logged out and never logged in here (one owner per account)
    pub foreign: HashSet<String>,
    /// every Bot's house in our groups (label rsarmy.dev/faction), by account: works.py credits a giver's goods to it
    pub faction: HashMap<String, String>,
    /// the Unbanked (label rsarmy.dev/faction=unbanked), Oathbreaker included (oath.rs)
    pub unbanked: HashSet<String>,
    /// sworn to the Unbanked's oath (label rsarmy.dev/oath=unbanked): they never bank or note
    pub sworn: HashSet<String>,
    /// shunned by this process; kept out of `unbanked`/`sworn` until the relist shows the labels gone
    pub shunned: HashSet<String>,
    /// shuns waiting for the controller's label patch: (account, reason)
    pub shun: Vec<(String, String)>,
    /// annotated recruit Bots of our groups (the roster adds the ones it lacks)
    pub recruits: Vec<Recruit>,
}

/// The annotation that makes a new Bot a recruit: its value says who awarded it and why (docs/FACTIONS.md, growth).
pub const RECRUIT: &str = "rsarmy.dev/recruit";

/// A Bot for an account the roster may not have yet: rcarmy's control poll adds it as a fresh member.
#[derive(Debug, Clone, PartialEq)]
pub struct Recruit { pub account: String, pub job: Job, pub site: Option<String>, pub stage: u8 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_is_pinned_to_rsarmy() {
        // the current context is the user's MTG cluster: this code must never fall back to it
        assert_eq!(kubeconfig_options().context.as_deref(), Some("rsarmy"));
        assert_eq!(NAMESPACE, "rsarmy");
    }

    #[test]
    fn jobs_parse_and_times_format() {
        assert_eq!(job_of("Buyer"), Some(Job::Buyer));
        assert_eq!(job_of("nope"), None);
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1795133391), "2026-11-20T00:09:51Z");
    }

    /// against the live rsarmy cluster (cargo test -- --ignored): the client connects, lists the Bots, and writes one
    /// status (a probe Bot's)
    #[tokio::test]
    #[ignore]
    async fn live_list_and_status() {
        let c = client().await.expect("client");
        let bots = list(&c, &["supply".into()]).await.expect("list");
        let flint = bots.get("Flint").expect("Flint's Bot");
        assert_eq!(flint.spec.job, "Buyer");
        let name = flint.metadata.name.clone().unwrap();
        let p = serde_json::json!({ "status": { "updated": rfc3339(crate::army::epoch()) } });
        api(&c).patch_status(&name, &PatchParams::default(), &Patch::Merge(&p)).await.expect("status patch");
    }

    /// Bot status `bank` (the steward planner's stock): left out until a bank was seen, coarse in the write key
    #[test]
    fn bank_in_status_without_churn() {
        let st = BotStatus { phase: Some("Busy".into()), ..Default::default() };
        assert!(status_patch(&st)["status"].as_object().unwrap().get("bank").is_none(), "never seen: the stored bank stays");
        assert!(status_patch(&st)["status"]["task"].is_null(), "the other fields still clear");
        let mut l = crate::army::Live::default();
        l.bank = Some([("steel_bar".to_string(), 12_345u32)].into_iter().collect());
        let a = summary(&l, Job::Smith, false, None, "swarm-0");
        assert_eq!(status_patch(&a)["status"]["bank"]["steel_bar"], 12_345);
        assert!(status_patch(&a)["status"]["bank"]["big_bones"].is_null() && status_patch(&a)["status"]["bank"].as_object().unwrap().contains_key("big_bones"), "a vanished item is nulled: the merge patch deletes it");
        assert_eq!((coarse(12_345), coarse(99), coarse(1_049)), (12_000, 99, 1_000));
        l.bank = Some([("steel_bar".to_string(), 12_399u32)].into_iter().collect());
        assert_eq!(key(&a), key(&summary(&l, Job::Smith, false, None, "swarm-0")), "a deposit of 54 bars: no new write");
        l.bank = Some([("steel_bar".to_string(), 13_000u32)].into_iter().collect());
        assert_ne!(key(&a), key(&summary(&l, Job::Smith, false, None, "swarm-0")));
    }

    #[test]
    fn a_cleared_field_is_sent_as_null() {
        // a merge patch removes only the keys it names with null: a cleared task / incident / error must be named
        let st = BotStatus { phase: Some("Busy".into()), ..Default::default() };
        let p = serde_json::json!({ "status": st });
        for k in ["task", "lastError", "lastIncident", "since", "position"] {
            assert!(p["status"].as_object().unwrap().get(k).is_some_and(|v| v.is_null()), "{k} must be an explicit null: {p}");
        }
        assert_eq!(p["status"]["phase"], "Busy");
        // the apiserver's copy (nulls removed) still reads back
        let back: BotStatus = serde_json::from_value(serde_json::json!({ "phase": "Idle" })).unwrap();
        assert_eq!(back.phase.as_deref(), Some("Idle"));
        assert!(back.last_incident.is_none());
    }

    #[test]
    fn stale_triage_is_not_current() {
        let feed = |t: u64| format!(r#"{{"t": {t}, "clusters": [{{"rank": 1, "class": "path", "job": "Miner", "place": "x", "detail": "d", "bots": ["Ann"]}}]}}"#);
        let now = 1_800_000_000;
        assert_eq!(incidents_from(&feed(now - 60), now).get("Ann").map(|i| i.class.as_str()), Some("path"));
        assert!(incidents_from(&feed(now - INCIDENT_MAX_AGE_S - 1), now).is_empty(), "older than 30 min");
        assert!(incidents_from(&feed(0), now).is_empty(), "no time");
        assert!(incidents_from(r#"{"down": "ARMY DOWN"}"#, now).is_empty(), "the feed's down payload");
        assert!(incidents_from("not json", now).is_empty());
    }

    #[test]
    fn selector_names_the_groups() { assert_eq!(selector(&["rc".into(), "fleet".into()]), "rsarmy.dev/group in (rc,fleet)"); }
}
