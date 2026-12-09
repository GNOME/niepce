/*
 * niepce - niepce/ui/app_controller.rs
 *
 * Copyright (C) 2024-2026 Hubert Figuière
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

use std::rc::Rc;
use std::sync::Arc;

use crate::log;
use crate::toolkit::{Configuration, Controller, UndoHistory, UndoTransaction};

/// AppController trait allow getting a few App only pieces. Notably
/// app configuration and undo.
pub trait AppController {
    fn begin_undo(&self, transaction: UndoTransaction);
    fn undo_history(&self) -> &UndoHistory;
    fn clear_undo_history(&self) {
        self.undo_history().clear();
    }
    fn config(&self) -> Arc<Configuration>;

    /// Start the controller event loop
    /// Like `Controller::start<>` but takes an `Arc<>`
    fn start<T: Controller + 'static>(this: &Rc<T>)
    where
        Self: Sized,
    {
        let rx = this.receiver();
        let ctrl = this.clone();
        super::channels::receiver_attach(rx, move |e| {
            log::trace!(
                "dialog dispatching for {}:{:p}",
                std::any::type_name::<T>(),
                Rc::as_ptr(&ctrl)
            );
            ctrl.dispatch(e);
        });
    }
}
