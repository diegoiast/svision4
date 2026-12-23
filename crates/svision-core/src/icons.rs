// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Names of icons in the XDG icon naming specification, as constants:
//! `Action::icon(icons::actions::DOCUMENT_OPEN)`. An icon may also be named
//! by any string, such as an application's own icon name.

/// Icons of actions (`actions` in an icon theme).
pub mod actions {
    pub const APPLICATION_EXIT: &str = "application-exit";
    pub const DOCUMENT_NEW: &str = "document-new";
    pub const DOCUMENT_OPEN: &str = "document-open";
    pub const DOCUMENT_SAVE: &str = "document-save";
    pub const DOCUMENT_SAVE_AS: &str = "document-save-as";
    pub const EDIT_COPY: &str = "edit-copy";
    pub const EDIT_CUT: &str = "edit-cut";
    pub const EDIT_DELETE: &str = "edit-delete";
    pub const EDIT_FIND: &str = "edit-find";
    pub const EDIT_PASTE: &str = "edit-paste";
    pub const EDIT_REDO: &str = "edit-redo";
    pub const EDIT_UNDO: &str = "edit-undo";
    pub const GO_HOME: &str = "go-home";
    pub const GO_NEXT: &str = "go-next";
    pub const GO_PREVIOUS: &str = "go-previous";
    pub const GO_UP: &str = "go-up";
    pub const HELP_ABOUT: &str = "help-about";
    pub const LIST_ADD: &str = "list-add";
    pub const LIST_REMOVE: &str = "list-remove";
    pub const VIEW_REFRESH: &str = "view-refresh";
    pub const WINDOW_CLOSE: &str = "window-close";
}

/// The icons of files and folders, as their MIME types name them.
pub mod mimetypes {
    pub const INODE_DIRECTORY: &str = "inode-directory";
    pub const TEXT_X_GENERIC: &str = "text-x-generic";
}
