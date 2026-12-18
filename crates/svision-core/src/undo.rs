// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Undo and redo: a stack of commands that change a target.

/// One undoable change to a target `T` (a line of text, a document, ...).
///
/// A command is created after its change was made, and must be able to
/// apply it again ([`redo`](Self::redo)) and take it back
/// ([`undo`](Self::undo)).
pub trait UndoCommand<T> {
    /// Takes the change back.
    fn undo(&self, target: &mut T);

    /// Applies the change again.
    fn redo(&self, target: &mut T);

    /// Tries to absorb `next`, pushed right after this command, so both
    /// undo as one step (a run of typed characters, say). Returns whether
    /// it did; by default nothing merges.
    fn merge(&mut self, next: &Self) -> bool
    where
        Self: Sized,
    {
        let _ = next;
        false
    }

    /// A short name for menus: "Typing", "Deletion", ...
    fn text(&self) -> String {
        String::new()
    }
}

/// History of [`UndoCommand`]s, with an undo/redo position.
///
/// ```
/// use svision_core::{UndoCommand, UndoStack};
///
/// struct Add(i32);
/// impl UndoCommand<i32> for Add {
///     fn undo(&self, total: &mut i32) {
///         *total -= self.0;
///     }
///     fn redo(&self, total: &mut i32) {
///         *total += self.0;
///     }
/// }
///
/// let mut total = 0;
/// let mut stack = UndoStack::new(100);
/// total += 5;
/// stack.push(Add(5));
/// assert!(stack.undo(&mut total));
/// assert_eq!(total, 0);
/// assert!(stack.redo(&mut total));
/// assert_eq!(total, 5);
/// ```
#[derive(Clone, Debug)]
pub struct UndoStack<C> {
    commands: Vec<C>,
    /// How many commands are applied: `commands[..done]` can be undone,
    /// `commands[done..]` redone.
    done: usize,
    /// Most commands kept; the oldest go first. 0 keeps all.
    limit: usize,
    /// The next push may merge into the top command.
    open: bool,
}

impl<C> UndoStack<C> {
    /// An empty stack keeping at most `limit` commands (0: no limit).
    pub fn new(limit: usize) -> Self {
        Self {
            commands: Vec::new(),
            done: 0,
            limit,
            open: false,
        }
    }

    /// Adds a command whose change was just made. Drops what could be
    /// redone, and merges into the previous command when that one accepts
    /// it, unless [`seal`](Self::seal)ed in between.
    pub fn push<T>(&mut self, command: C)
    where
        C: UndoCommand<T>,
    {
        self.commands.truncate(self.done);
        if self.open
            && let Some(top) = self.commands.last_mut()
            && top.merge(&command)
        {
            return;
        }
        self.commands.push(command);
        self.done = self.commands.len();
        self.open = true;
        self.enforce_limit();
    }

    /// Ends the current group: the next push will not merge into the top
    /// command. Call it when the user moves elsewhere, say.
    pub fn seal(&mut self) {
        self.open = false;
    }

    /// Takes back the last applied command. Returns whether there was one.
    pub fn undo<T>(&mut self, target: &mut T) -> bool
    where
        C: UndoCommand<T>,
    {
        if !self.can_undo() {
            return false;
        }
        self.done -= 1;
        self.commands[self.done].undo(target);
        self.open = false;
        true
    }

    /// Applies the next undone command again. Returns whether there was one.
    pub fn redo<T>(&mut self, target: &mut T) -> bool
    where
        C: UndoCommand<T>,
    {
        if !self.can_redo() {
            return false;
        }
        self.commands[self.done].redo(target);
        self.done += 1;
        self.open = false;
        true
    }

    pub fn can_undo(&self) -> bool {
        self.done > 0
    }

    pub fn can_redo(&self) -> bool {
        self.done < self.commands.len()
    }

    /// The name of what [`undo`](Self::undo) would take back.
    pub fn undo_text<T>(&self) -> Option<String>
    where
        C: UndoCommand<T>,
    {
        self.can_undo().then(|| self.commands[self.done - 1].text())
    }

    /// The name of what [`redo`](Self::redo) would apply.
    pub fn redo_text<T>(&self) -> Option<String>
    where
        C: UndoCommand<T>,
    {
        self.can_redo().then(|| self.commands[self.done].text())
    }

    /// Forgets all history.
    pub fn clear(&mut self) {
        self.commands.clear();
        self.done = 0;
        self.open = false;
    }

    /// How many commands are kept, done and undone.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// How many commands can be undone.
    pub fn undo_count(&self) -> usize {
        self.done
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Sets the most commands kept (0: no limit), dropping the oldest.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.enforce_limit();
    }

    fn enforce_limit(&mut self) {
        if self.limit > 0 && self.commands.len() > self.limit {
            let extra = self.commands.len() - self.limit;
            self.commands.drain(..extra);
            self.done = self.done.saturating_sub(extra);
        }
    }
}

impl<C> Default for UndoStack<C> {
    /// Keeps the last 100 commands, like svision3.
    fn default() -> Self {
        Self::new(100)
    }
}
