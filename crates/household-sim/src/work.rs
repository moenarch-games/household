//! Work has a course: every day there counts for or against somebody, by whether they came on
//! time, rested, in good spirits and able. Enough good days, and enough skill, lead a step up;
//! enough bad ones a step down, and at last out.

use crate::catalogue::{Need, Skill};
use crate::family::SCHOOL;
use crate::person::{DAY, Deed, Moment, Person, PersonId};
use crate::world::{Event, Refusal, World};
use serde::{Deserialize, Serialize};

/// A line of work. They differ in what one has to be able to do, in hours and in pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Line {
    Archive,
    Kitchen,
    Signs,
    Buses,
    Joinery,
    Concerts,
    Nursery,
    /// Where children go. It asks for nothing and pays nothing.
    School,
}

/// How much of the day goes to work.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Hours {
    Short,
    #[default]
    Full,
    Long,
}

impl Hours {
    pub const ALL: [Self; 3] = [Self::Short, Self::Full, Self::Long];

    /// Minutes more or less than the usual day.
    #[must_use]
    pub const fn more(self) -> i32 {
        match self {
            Self::Short => -180,
            Self::Full => 0,
            Self::Long => 120,
        }
    }
}

/// Steps in a line of work.
pub const GRADES: usize = 4;
/// How well one has to know the trade to be taken on.
pub const ENTRY: i32 = 20;
/// Where one's standing begins, and begins again after a step up.
pub const BEGINS: i16 = 35;
/// Minutes of practice in a day of work that asks for a skill, by how long it is.
const LEARNS: [i32; 3] = [35, 60, 90];
/// How much has to speak for somebody on a day for them to go home content with it.
const GOOD_DAY: i16 = 5;

impl Line {
    /// What the grown-up can choose from.
    pub const ALL: [Self; 7] = [
        Self::Archive,
        Self::Kitchen,
        Self::Signs,
        Self::Buses,
        Self::Joinery,
        Self::Concerts,
        Self::Nursery,
    ];

    #[must_use]
    pub const fn titles(self) -> [&'static str; GRADES] {
        match self {
            Self::Archive => [
                "Archive clerk",
                "Archivist",
                "Senior archivist",
                "Head of the archive",
            ],
            Self::Kitchen => ["Kitchen hand", "Canteen cook", "Second cook", "Head cook"],
            Self::Signs => [
                "Sign writer's help",
                "Sign writer",
                "Poster painter",
                "Stage painter",
            ],
            Self::Buses => ["Bus cleaner", "Bus driver", "Senior driver", "Shift leader"],
            Self::Joinery => ["Joiner's help", "Joiner", "Cabinet maker", "Master joiner"],
            Self::Concerts => [
                "Page turner",
                "Accompanist",
                "Music teacher",
                "Concert pianist",
            ],
            Self::Nursery => [
                "Nursery hand",
                "Gardener",
                "Senior gardener",
                "Head of the nursery",
            ],
            Self::School => ["Pupil"; GRADES],
        }
    }

    /// For an hour.
    #[must_use]
    pub const fn pays(self) -> [i32; GRADES] {
        match self {
            Self::Archive => [12, 15, 20, 27],
            Self::Kitchen => [11, 15, 20, 28],
            Self::Signs => [11, 14, 19, 27],
            Self::Buses => [11, 13, 15, 17],
            Self::Joinery => [11, 15, 19, 26],
            Self::Concerts => [10, 14, 20, 30],
            Self::Nursery => [11, 14, 18, 25],
            Self::School => [0; GRADES],
        }
    }

    /// What one needs to be able to do. Driving a bus takes only a clear head.
    #[must_use]
    pub const fn skill(self) -> Option<Skill> {
        match self {
            Self::Archive => Some(Skill::Learning),
            Self::Kitchen => Some(Skill::Cooking),
            Self::Signs => Some(Skill::Painting),
            Self::Buses => None,
            Self::Joinery => Some(Skill::Woodwork),
            Self::Concerts => Some(Skill::Music),
            Self::Nursery => Some(Skill::Gardening),
            Self::School => None,
        }
    }

    /// How well, on each step.
    #[must_use]
    pub const fn asks(self, grade: u8) -> i32 {
        [15, 35, 55, 75][if grade > 3 { 3 } else { grade as usize }]
    }

    /// Its days, Monday first, and its hours in minutes of the day.
    #[must_use]
    pub const fn times(self) -> ([bool; 7], u16, u16) {
        const WEEK: [bool; 7] = [true, true, true, true, true, false, false];
        const LATE: [bool; 7] = [false, true, true, true, true, true, false];
        match self {
            Self::Archive => (WEEK, 8 * 60, 15 * 60),
            Self::Kitchen => (LATE, 10 * 60, 17 * 60),
            Self::Signs => (WEEK, 11 * 60, 17 * 60),
            Self::Buses => (LATE, 10 * 60, 18 * 60),
            Self::Joinery => (WEEK, 9 * 60, 16 * 60),
            Self::Concerts => (LATE, 13 * 60, 19 * 60),
            Self::Nursery => (WEEK, 8 * 60, 15 * 60),
            Self::School => (WEEK, 8 * 60, 13 * 60),
        }
    }
}

/// What spoke for or against somebody on a day of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    OnTime,
    Late,
    Rested,
    Tired,
    Cheerful,
    Low,
    Able,
    /// They know too little for what they do.
    Unable,
    /// They know what they work for.
    Purpose,
    LongDay,
    ShortDay,
    Missed,
}

/// Somebody's work outside the lot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub line: Line,
    /// The step they are on, from 0.
    pub grade: u8,
    /// How they stand there, from 0 to 100.
    pub standing: i16,
    pub hours: Hours,
    /// Which days of the week, Monday first.
    pub days: [bool; 7],
    /// From when to when on a usual day, in minutes of the day.
    pub from: u16,
    pub to: u16,
    /// How the last day counted.
    pub marks: Vec<(Mark, i8)>,
}

impl Job {
    #[must_use]
    pub fn new(line: Line, grade: u8) -> Self {
        let (days, from, to) = line.times();
        Self {
            line,
            grade,
            standing: BEGINS,
            hours: Hours::Full,
            days,
            from,
            to,
            marks: Vec::new(),
        }
    }

    #[must_use]
    pub fn title(&self) -> &'static str {
        self.line.titles()[usize::from(self.grade).min(GRADES - 1)]
    }

    /// For an hour.
    #[must_use]
    pub fn pay(&self) -> i32 {
        self.line.pays()[usize::from(self.grade).min(GRADES - 1)]
    }

    /// Whether they were up to their work on their last day there. Where no skill is asked for, it
    /// takes a clear head.
    #[must_use]
    pub fn is_able(&self) -> bool {
        let takes = self.line.skill().map_or(Mark::Rested, |_| Mark::Able);
        self.marks.iter().any(|(mark, _)| *mark == takes)
    }

    /// When they leave work, in minutes of the day.
    #[must_use]
    pub fn leaves(&self) -> u16 {
        let to = i32::from(self.to) + self.hours.more();
        to.clamp(i32::from(self.from) + 120, 24 * 60) as u16
    }

    /// For a day.
    #[must_use]
    pub fn wage(&self) -> i32 {
        i32::from(self.leaves() - self.from) * self.pay() / 60
    }

    /// For a week without a day missed.
    #[must_use]
    pub fn weekly(&self) -> i32 {
        self.wage() * self.days.iter().filter(|day| **day).count() as i32
    }

    /// Whether it is a child's, who neither gets on there nor is sent away.
    #[must_use]
    pub fn is_school(&self) -> bool {
        self.line == Line::School
    }

    /// The skill the next step asks for, and how much of it. None at the top, and none at school.
    #[must_use]
    pub fn next(&self) -> Option<(Option<Skill>, i32)> {
        let grade = self.grade + 1;
        (usize::from(grade) < GRADES && !self.is_school())
            .then(|| (self.line.skill(), self.line.asks(grade)))
    }
}

impl World {
    /// Whether somebody would be taken on.
    pub fn may_take(&self, person: &Person, line: Line) -> Result<(), Refusal> {
        if person.is_child() {
            return Err(Refusal::TooYoung);
        }
        if person.job.as_ref().is_some_and(|job| job.line == line) {
            return Err(Refusal::NotPossible);
        }
        let able = line.skill().is_none_or(|s| person.skill(s) >= ENTRY);
        able.then_some(()).ok_or(Refusal::NotSkilled)
    }

    /// Somebody begins in another line of work, at its foot, from tomorrow.
    pub(crate) fn take_job(&mut self, id: PersonId, line: Line) -> Result<(), Refusal> {
        let person = self.person(id).ok_or(Refusal::Unknown)?;
        if person.lot().is_none() {
            return Err(Refusal::NotPossible);
        }
        self.may_take(person, line)?;
        let day = self.day();
        if let Some(person) = self.state.people.get_mut(&id) {
            person.job = Some(Job::new(line, 0));
            person.worked = Some(day);
        }
        self.drop_duty(id);
        self.tell(Event::TookJob(id));
        Ok(())
    }

    pub(crate) fn give_up_job(&mut self, id: PersonId) -> Result<(), Refusal> {
        let person = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        if person.lot().is_none() {
            return Err(Refusal::NotPossible);
        }
        if person.is_child() {
            return Err(Refusal::TooYoung);
        }
        person.job.take().ok_or(Refusal::NotPossible)?;
        self.drop_duty(id);
        Ok(())
    }

    /// How the day that begins now will count, from how they come to it.
    pub(crate) fn mark_day(person: &Person, late: i64) -> Vec<(Mark, i8)> {
        let Some(job) = &person.job else {
            return Vec::new();
        };
        let mut marks = vec![if late <= 15 {
            (Mark::OnTime, 1)
        } else {
            (Mark::Late, -(2 + (late / 25).min(5) as i8))
        }];
        match person.needs.of(Need::Sleep) {
            60.. => marks.push((Mark::Rested, 1)),
            40..60 => {}
            _ => marks.push((Mark::Tired, -4)),
        }
        match person.mood() {
            60.. => marks.push((Mark::Cheerful, 1)),
            38..60 => {}
            _ => marks.push((Mark::Low, -3)),
        }
        if let Some(skill) = job.line.skill() {
            match person.skill(skill) - job.line.asks(job.grade) {
                10.. => marks.push((Mark::Able, 2)),
                0..10 => marks.push((Mark::Able, 1)),
                -12..0 => marks.push((Mark::Unable, -2)),
                _ => marks.push((Mark::Unable, -5)),
            }
        }
        if person.has_purpose() {
            marks.push((Mark::Purpose, 2));
        }
        match job.hours {
            Hours::Long => marks.push((Mark::LongDay, 2)),
            Hours::Short => marks.push((Mark::ShortDay, -2)),
            Hours::Full => {}
        }
        marks
    }

    /// The day's marks go into somebody's standing, which may lead up or down a step.
    pub(crate) fn count_day(&mut self, id: PersonId, person: &mut Person) {
        let now = self.state.step;
        let can = |person: &Person, skill: Option<Skill>, asks| {
            skill.is_none_or(|skill| person.skill(skill) >= asks)
        };
        let up = person
            .job
            .as_ref()
            .and_then(Job::next)
            .is_some_and(|(skill, asks)| can(person, skill, asks));
        let Some(job) = person.job.as_mut().filter(|job| !job.is_school()) else {
            return;
        };
        let sum: i16 = job.marks.iter().map(|&(_, by)| i16::from(by)).sum();
        job.standing = (job.standing + sum).clamp(0, 100);
        let good = sum >= GOOD_DAY;
        if job.standing == 100 && up {
            (job.grade, job.standing) = (job.grade + 1, BEGINS);
            person.feel(Moment::SteppedUp, None, now);
            self.tell(Event::SteppedUp(id));
        } else if job.standing == 0 && job.grade > 0 {
            (job.grade, job.standing) = (job.grade - 1, 60);
            person.feel(Moment::SteppedDown, None, now);
            self.tell(Event::SteppedDown(id));
        } else if job.standing == 0 {
            person.job = None;
            person.feel(Moment::SteppedDown, None, now);
            self.tell(Event::Dismissed(id));
        }
        if good {
            person.feel(Moment::GoodDay, None, now);
        }
    }

    /// Somebody did not come at all.
    pub(crate) fn miss_day(&mut self, id: PersonId, person: &mut Person) {
        person.worked = Some(self.state.step / DAY);
        person.feel(Moment::MissedWork, None, self.state.step);
        self.tell(Event::MissedWork(id));
        if let Some(job) = &mut person.job {
            job.marks = vec![(Mark::Missed, -20)];
        }
        self.count_day(id, person);
    }

    /// What a day at work or at school teaches.
    pub(crate) fn learn_at_work(&mut self, id: PersonId, person: &mut Person) {
        if person.is_child() {
            self.practise(id, person, SCHOOL.0, SCHOOL.1);
            return;
        }
        let Some(job) = &person.job else { return };
        let minutes = LEARNS[job.hours as usize];
        if let Some(skill) = job.line.skill() {
            self.practise(id, person, skill, minutes);
        }
    }

    /// Whoever is in the same line of work gets to know each other there, the longer the day the
    /// better: it is another way than visits to be on good terms with who lives next door.
    pub(crate) fn know_from_work(&self, person: &mut Person) {
        let Some(job) = &person.job else { return };
        let (line, by) = (job.line, 2 * job.hours as i32);
        let (day, ours) = (self.day(), person.household);
        let there = self.state.people.iter().filter(|(_, other)| {
            let same = other.job.as_ref().is_some_and(|job| {
                job.line == line && job.marks.iter().all(|(mark, _)| *mark != Mark::Missed)
            });
            same && other.worked == Some(day) && other.household != ours
        });
        for (&other, _) in there.filter(|_| by > 0) {
            person.remember(other, by, Deed::WorkedTogether);
        }
    }

    /// When the money runs out or the bills stay unpaid, somebody without work looks for some, whatever they would
    /// rather do.
    pub(crate) fn seek_work(&mut self) {
        let poor: Vec<_> = (self.state.households.iter())
            .filter(|&(&id, home)| home.owed > 0 || home.money < self.weekly_bills(id) / 5)
            .map(|(&id, _)| id)
            .collect();
        for household in poor {
            let idle = self
                .members(household)
                .find(|(_, p)| p.job.is_none() && p.lot().is_some());
            let Some((id, person)) = idle else { continue };
            let open = |line: &Line| self.may_take(person, *line).is_ok();
            let suits = |line: &Line| line.skill().map_or(0, |skill| person.skill(skill));
            let best = Line::ALL.into_iter().filter(open).max_by_key(suits);
            if let Some(line) = best {
                let _ = self.take_job(id, line);
            }
        }
    }
}
