//! What the elements of a drawing refer to, and how much it draws because of that.
//!
//! A few hundred bytes of `<use>`, patterns, markers or masks that repeat one another can ask for
//! billions of elements, which would hang whatever draws them.

use std::collections::HashMap;
use std::ops::Range;

use crate::css::{Reference, Rule, Selectors, Subject};
use crate::vocabulary::Reach;
use crate::{Error, MAX_DRAWN};

/// The most references that may lead to one another.
const MAX_CHAIN: usize = 32;
/// The most elements that may paint one another's fill, stroke and markers.
const MAX_PAINTS: usize = 32;
/// The most steps to spend on finding out.
const MAX_STEPS: usize = 10_000_000;

/// What is left to spend on finding out.
pub(crate) struct Steps(usize);

impl Steps {
    pub(crate) fn take(&mut self, steps: usize) -> Result<(), Error> {
        self.0 = self.0.checked_sub(steps).ok_or(Error::TooComplex)?;
        Ok(())
    }
}

/// An element that stays.
pub(crate) struct Node {
    pub name: &'static str,
    /// The index of the element it is in.
    pub parent: Option<usize>,
    /// The index after that of the last element in it.
    pub end: usize,
    /// Where the written document holds its id.
    pub id: Range<usize>,
    /// Where the written document holds its classes.
    pub class: Range<usize>,
}

/// The elements that stay, in document order, and what they refer to.
#[derive(Default)]
pub(crate) struct Graph {
    pub nodes: Vec<Node>,
    /// The elements that refer to others, by index, in order.
    pub references: Vec<(usize, Reference)>,
    pub rules: Vec<Rule>,
}

impl Graph {
    /// Whether what `svg`, the written document, draws stays within the limits.
    pub(crate) fn check(&self, svg: &str) -> Result<(), Error> {
        if self.references.is_empty() && self.rules.is_empty() {
            return Ok(());
        }
        let mut ids: HashMap<&str, usize> = HashMap::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if !node.id.is_empty() {
                // The first element with an id is the one it stands for.
                ids.entry(&svg[node.id.clone()]).or_insert(index);
            }
        }
        let mut cost = Cost {
            graph: self,
            svg,
            ids,
            draws: Vec::new(),
            paints: Vec::new(),
            sets: vec![Vec::new()],
            known: HashMap::new(),
            steps: Steps(MAX_STEPS),
        };
        cost.resolve()?;
        cost.of(0, 0).map(drop)
    }
}

/// What an element draws.
#[derive(Clone, Copy)]
struct Drawn {
    /// How many elements, itself included.
    elements: u64,
    /// How many references lead on from it, one after another.
    chain: usize,
}

impl Drawn {
    /// Adds what a reference leads to, `times` over.
    fn add(&mut self, other: Self, times: u64) {
        self.elements = self.elements.saturating_add(other.elements.saturating_mul(times));
        self.chain = self.chain.max(other.chain + 1);
    }
}

/// Counts what an element draws.
struct Cost<'a> {
    graph: &'a Graph,
    svg: &'a str,
    ids: HashMap<&'a str, usize>,
    /// The elements each element draws once more, by the index of the one that does, in order.
    draws: Vec<(usize, usize)>,
    /// What paints each element: the index of a set.
    paints: Vec<usize>,
    /// The elements that paint together. The first set is empty.
    sets: Vec<Vec<usize>>,
    /// What the elements referred to draw; `None` while it is counted.
    known: HashMap<usize, Option<Drawn>>,
    steps: Steps,
}

impl Cost<'_> {
    /// Finds the elements that every element refers to.
    fn resolve(&mut self) -> Result<(), Error> {
        let graph = self.graph;
        let rules: Vec<(Selectors<'_>, &[Reference])> =
            graph.rules.iter().map(|rule| (Selectors::new(&rule.selectors), rule.references.as_slice())).collect();
        let mut references = graph.references.iter().peekable();
        for (index, node) in graph.nodes.iter().enumerate() {
            let inherited = node.parent.map_or(0, |parent| self.paints[parent]);
            let mut painted: Vec<usize> = Vec::new();
            let subject = Element { graph, svg: self.svg, index };
            while let Some((_, reference)) = references.next_if(|(owner, _)| *owner == index) {
                self.refer(index, reference, &mut painted);
            }
            for (selectors, references) in &rules {
                if selectors.matches(subject, &mut self.steps)? {
                    self.steps.take(references.len())?;
                    for reference in *references {
                        self.refer(index, reference, &mut painted);
                    }
                }
            }
            if painted.is_empty() {
                self.paints.push(inherited);
                continue;
            }
            // An element in it may turn to what it inherits.
            painted.extend_from_slice(&self.sets[inherited]);
            self.steps.take(painted.len())?;
            painted.sort_unstable();
            painted.dedup();
            if painted.len() > MAX_PAINTS {
                return Err(Error::TooComplex);
            }
            self.paints.push(self.sets.len());
            self.sets.push(painted);
        }
        Ok(())
    }

    fn refer(&mut self, index: usize, reference: &Reference, painted: &mut Vec<usize>) {
        let Some(target) = self.ids.get(reference.id.as_str()).copied() else { return };
        // A gradient draws nothing.
        if matches!(self.graph.nodes[target].name, "linearGradient" | "radialGradient") {
            return;
        }
        match reference.reach {
            Reach::Nothing => {}
            Reach::Draw => self.draws.push((index, target)),
            Reach::Paint => painted.push(target),
        }
    }

    /// What `target` draws, when `chain` references led to it.
    fn of(&mut self, target: usize, chain: usize) -> Result<Drawn, Error> {
        match self.known.get(&target) {
            Some(Some(drawn)) if chain + drawn.chain <= MAX_CHAIN => return Ok(*drawn),
            None if chain <= MAX_CHAIN => self.known.insert(target, None),
            // It is in what it draws, or the chain is too long.
            _ => return Err(Error::TooComplex),
        };
        let nodes = target..self.graph.nodes[target].end;
        self.steps.take(nodes.len())?;
        let mut total = Drawn { elements: nodes.len() as u64, chain: 0 };
        let first = self.draws.partition_point(|(owner, _)| *owner < nodes.start);
        let last = self.draws.partition_point(|(owner, _)| *owner < nodes.end);
        for draw in first..last {
            let (owner, drawn) = self.draws[draw];
            let drawn = self.of(drawn, chain + 1)?;
            total.add(drawn, 1);
            // What a `<use>` draws is painted the way it is.
            if self.graph.nodes[owner].name == "use" {
                self.paint(owner, chain, drawn.elements, &mut total)?;
            }
        }
        for index in nodes {
            self.paint(index, chain, 1, &mut total)?;
        }
        if total.elements > MAX_DRAWN {
            return Err(Error::TooComplex);
        }
        self.known.insert(target, Some(total));
        Ok(total)
    }

    /// Adds what painting the element at `index` draws to `total`, `times` over.
    fn paint(&mut self, index: usize, chain: usize, times: u64, total: &mut Drawn) -> Result<(), Error> {
        let set = self.paints[index];
        self.steps.take(self.sets[set].len())?;
        for paint in 0..self.sets[set].len() {
            total.add(self.of(self.sets[set][paint], chain + 1)?, times);
        }
        Ok(())
    }
}

/// An element as a selector sees it.
#[derive(Clone, Copy)]
struct Element<'a> {
    graph: &'a Graph,
    svg: &'a str,
    index: usize,
}

impl Subject for Element<'_> {
    fn name(&self) -> &str {
        self.graph.nodes[self.index].name
    }

    fn id(&self) -> &str {
        &self.svg[self.graph.nodes[self.index].id.clone()]
    }

    fn classes(&self) -> &str {
        &self.svg[self.graph.nodes[self.index].class.clone()]
    }

    fn parent(&self) -> Option<Self> {
        self.graph.nodes[self.index].parent.map(|index| Self { index, ..*self })
    }
}
