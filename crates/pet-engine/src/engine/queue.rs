//! 이벤트 큐: 요청을 도착 순서대로 하나씩 반영한다.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering;

use pet_core::event::{CommonEvent, SessionKey};
use pet_ipc::HookRequest;

use super::{Engine, lock};
use crate::ack::{ActiveApp, app_ack_target};
use crate::opened::Opened;

/// 이벤트 큐의 일 하나.
pub(super) enum Job {
    /// 수정 직전이 아닌 요청. `pid`는 큐에 넣기 전에 정한 에이전트 pid.
    Observe {
        conn: usize,
        req: HookRequest,
        ev: CommonEvent,
        pid: Option<u32>,
        now_ms: u64,
    },
    /// 이미 답한 수정 직전 요청의 상태 반영.
    PreEdit { ev: CommonEvent },
    /// 세션 열림 감시가 찾은 대화형 세션(첫 프롬프트 전).
    Open { o: Opened, now_ms: u64 },
    /// 앱을 끄기 전에 저장한 세션 되살리기(`start_with`가 맨 앞에 넣는다).
    Restore { now_ms: u64 },
    /// 완료 확인: 펫 클릭(세션 키, snapshot 키).
    Ack(SessionKey),
    /// 완료 확인: 앞 앱이 된 앱(그 앱에 확인 안 된 완료가 하나뿐일 때만).
    AckApp(ActiveApp),
}

#[derive(Default)]
pub(super) struct Events {
    pub(super) jobs: VecDeque<Job>,
    /// 꺼낸 일을 처리하는 중.
    pub(super) busy: bool,
    pub(super) stop: bool,
}

impl Engine {
    /// 지금까지 큐에 들어간 이벤트가 모두 반영될 때까지 기다린다(이벤트 스레드가 멈췄으면 바로 돌아온다).
    pub fn flush(&self) {
        let mut q = lock(&self.events);
        while (!q.jobs.is_empty() || q.busy) && !q.stop {
            q = self.events_cv.wait(q).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub(super) fn enqueue(&self, job: Job) {
        {
            let mut q = lock(&self.events);
            if q.stop {
                return;
            }
            q.jobs.push_back(job);
        }
        if self.queued.load(Ordering::SeqCst) {
            self.events_cv.notify_all();
        } else {
            self.drain();
        }
    }

    /// 이벤트 스레드 없이 쓸 때: 부른 스레드에서 큐를 비운다.
    fn drain(&self) {
        let _gate = lock(&self.drain_gate);
        while let Some(job) = self.next_job() {
            self.run_job(job);
        }
    }

    /// 큐에서 하나 꺼낸다. 비었으면 busy를 내리고 기다리는 쪽을 깨운다.
    fn next_job(&self) -> Option<Job> {
        let mut q = lock(&self.events);
        let job = q.jobs.pop_front();
        q.busy = job.is_some();
        if job.is_none() {
            self.events_cv.notify_all();
        }
        job
    }

    /// 이벤트 스레드를 쓰게 한다(`start_with`가 서버보다 먼저 부른다).
    pub(crate) fn use_event_thread(&self) {
        self.queued.store(true, Ordering::SeqCst);
    }

    /// 저장한 세션을 첫 이벤트보다 먼저 되살린다.
    pub(crate) fn queue_restore(&self, now_ms: u64) {
        self.enqueue(Job::Restore { now_ms });
    }

    /// 이벤트 스레드 본체. `stop_events`까지 큐를 도착 순서로 처리한다.
    pub(crate) fn run_events(&self) {
        loop {
            let job = {
                let mut q = lock(&self.events);
                loop {
                    if q.stop {
                        q.busy = false;
                        self.events_cv.notify_all();
                        return;
                    }
                    if let Some(job) = q.jobs.pop_front() {
                        q.busy = true;
                        break job;
                    }
                    q.busy = false;
                    self.events_cv.notify_all();
                    q = self.events_cv.wait(q).unwrap_or_else(|e| e.into_inner());
                }
            };
            self.run_job(job);
        }
    }

    /// 이벤트 스레드를 멈춘다. 아직 처리하지 않은 이벤트는 버린다.
    pub(crate) fn stop_events(&self) {
        let mut q = lock(&self.events);
        q.stop = true;
        q.jobs.clear();
        self.events_cv.notify_all();
    }

    fn run_job(&self, job: Job) {
        // 이벤트 하나의 panic이 큐를 멈추지 않게 한다.
        let _ = catch_unwind(AssertUnwindSafe(|| match job {
            Job::Observe {
                conn,
                req,
                ev,
                pid,
                now_ms,
            } => self.observe(self.connectors[conn].as_ref(), &req, ev, pid, now_ms),
            Job::PreEdit { ev } => self.apply_pre_edit(&ev),
            Job::Open { o, now_ms } => self.apply_open(o, now_ms),
            Job::Restore { now_ms } => self.restore_sessions(now_ms),
            Job::Ack(key) => {
                lock(&self.state).tracker.acknowledge(&key);
            }
            Job::AckApp(app) => {
                let mut st = lock(&self.state);
                if let Some(key) = app_ack_target(&st.tracker.sessions(), &app) {
                    st.tracker.acknowledge(&key);
                }
            }
        }));
        self.publish();
    }
}
