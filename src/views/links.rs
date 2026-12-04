//! The links admin UI (`/`): table with instant search and column toggles,
//! add / edit form with a confirmation step, delete confirmation, copy.
//!
//! Data flow: the table renders on the server. Mutations call procedures
//! (server functions), then bump `version`, a signal the section reads on the
//! server, so Topcoat re-renders it with fresh rows. Search and column
//! visibility are signals applied in the browser (no round trip).

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Expr, Signal, expr, procedure, signal},
  view::{View, attributes, component, element_id, view},
};

use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::checkbox::checkbox;
use crate::components::copy_button::{CopySize, copy_button};
use crate::components::dialog::{
  dialog, dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::input::input;
use crate::components::kbd::kbd;
use crate::components::label::label;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::components::toast::Toast;
use crate::components::tooltip::{tooltip, tooltip_content};
use crate::features::auth::{public_origin, require_admin};
use crate::features::links::{self, LinkInput, NAME_MAX_CHARS, PREFIX_ZEROS_MAX};
use crate::state::AppState;
use crate::utils::slug::ID_MAX_CHARS;

const MENU_ITEM: &str = "flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 \
  text-left text-sm whitespace-nowrap outline-none select-none hover:bg-foreground/5";

// ---------------------------------------------------------------------------
// Procedures (each has its own HTTP endpoint: always re-check admin access)
// ---------------------------------------------------------------------------

fn link_input(name: String, link: String, prefix_zeros: String, enabled: bool) -> LinkInput {
  LinkInput {
    name,
    link,
    prefix_zeros,
    enabled,
  }
}

/// Create a link. `Ok(Ok(id))` on success, `Ok(Err(message))` for input errors.
#[procedure]
async fn create_link(
  cx: &Cx,
  id: String,
  name: String,
  link: String,
  prefix_zeros: String,
  enabled: bool,
) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  let input = link_input(name, link, prefix_zeros, enabled);
  Ok(links::create(state, &id, &input).await)
}

/// Update a link (everything but its id). Returns the id.
#[procedure]
async fn update_link(
  cx: &Cx,
  id: String,
  name: String,
  link: String,
  prefix_zeros: String,
  enabled: bool,
) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  let input = link_input(name, link, prefix_zeros, enabled);
  Ok(links::update(state, &id, &input).await)
}

/// Delete a link. Returns its id.
#[procedure]
async fn delete_link(cx: &Cx, id: String) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(links::delete(state, &id).await)
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

/// One row's data for the template.
struct Row {
  id: String,
  name: String,
  link: String,
  enabled: bool,
  prefix_zeros: i32,
  short_url: String,
  /// Lower-cased `id link name`, matched against the search box.
  haystack: String,
}

/// The whole links section for an admin. Reads `version` on the server so
/// bumping it after a write re-renders the section with fresh data.
#[component]
pub async fn links_section(cx: &Cx, toast: &Signal<Toast>) -> Result<impl View> {
  let version = signal(cx, || 0usize);
  let _ = version.get();
  let state = context::<AppState>(cx);
  let origin = public_origin(cx);
  let loaded = links::list(state).await;

  // Search box (filters rows in the browser).
  let search = signal(cx, String::new);
  // Runtime strings are wrapper objects in the browser: unwrap with
  // `toString()`, and rebuild one of the same class for the result.
  let query: Expr<String> = expr!({
    let s = search.get();
    raw!(
      "new (${s}.constructor)(${s}.toString().trim().toLowerCase())",
      s.trim().to_lowercase()
    )
  });

  // Column visibility (the "Columns" menu).
  let show_id = signal(cx, || true);
  let show_name = signal(cx, || true);
  let show_link = signal(cx, || true);
  let show_status = signal(cx, || true);
  let show_prefix = signal(cx, || true);

  // Add / edit form, then its confirmation dialog.
  let form_open = signal(cx, || false);
  let editing = signal(cx, || false);
  let f_id = signal(cx, String::new);
  let f_name = signal(cx, String::new);
  let f_link = signal(cx, String::new);
  let f_prefix = signal(cx, || "0".to_owned());
  let f_enabled = signal(cx, || true);
  let f_error = signal(cx, String::new);
  let confirm_open = signal(cx, || false);
  let saving = signal(cx, || false);

  // Delete confirmation.
  let delete_open = signal(cx, || false);
  let d_id = signal(cx, String::new);
  let deleting = signal(cx, || false);

  let columns_menu = element_id(cx);

  let rows = match &loaded {
    Ok(list) => list
      .iter()
      .map(|l| {
        let name = l.name.clone().unwrap_or_default();
        Row {
          haystack: format!("{} {} {}", l.id, l.link, name).to_lowercase(),
          short_url: format!("{origin}/{}", l.id),
          id: l.id.clone(),
          name,
          link: l.link.clone(),
          enabled: l.enabled,
          prefix_zeros: l.prefix_zeros,
        }
      })
      .collect::<Vec<_>>(),
    Err(_) => Vec::new(),
  };
  let load_error = loaded
    .as_ref()
    .err()
    .map(|e| {
      eprintln!("loading links failed: {e}");
      "Database error, try again.".to_owned()
    })
    .unwrap_or_default();
  let id_max = ID_MAX_CHARS.to_string();
  let name_max = NAME_MAX_CHARS.to_string();
  let prefix_max = PREFIX_ZEROS_MAX.to_string();

  Ok(view! {
    <div class="rise flex flex-col gap-6">
        <div class="flex flex-col gap-1">
            <h1 class="text-2xl font-semibold tracking-tight">"Links"</h1>
            <p class="text-sm text-muted-foreground">
                "Manage short links, targets, and redirect settings."
            </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
            <div class="relative w-full max-w-sm flex-1">
                input(
                    attrs: attributes! {
                        data-search=""
                        type="search"
                        class="pr-9"
                        placeholder="Filter links..."
                        aria-label="Filter links"
                        autocomplete="off"
                        :value=$(search.get())
                        @input=$(|e: Event| search.set(e.target.value))
                    }
                )
                <span
                    class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 max-sm:hidden"
                    :hidden=$(!search.get().is_empty())
                >
                    kbd("/")
                </span>
            </div>
            <div class="ms-auto flex items-center gap-2">
                tooltip(
                    button(
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Icon,
                        attrs: attributes! {
                            type="button"
                            aria-label="Refresh links"
                            @click=$(|_e: Event| {
                                version.increment();
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Links refreshed".to_owned(),
                                        description: "".to_owned(),
                                    },
                                );
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:refresh-cw"),
                            attrs: attributes! { class="size-4" }
                        )
                    )
                    tooltip_content("Refresh")
                )
                dropdown_menu(
                    dropdown_menu_trigger(
                        target: &columns_menu,
                        attrs: attributes! {
                            class=(button_variants(
                                ButtonVariant::Outline,
                                ButtonSize::Md,
                            ))
                        },
                        "Columns"
                        icon(
                            data: iconify_icon!("lucide:chevron-down"),
                            attrs: attributes! { class="size-4" }
                        )
                    )
                    dropdown_menu_content(
                        id: &columns_menu,
                        align: FloatingAlign::End,
                        <label class=(MENU_ITEM)>
                            checkbox(
                                attrs: attributes! {
                                    :checked=$(show_id.get())
                                    @change=$(|e: Event| show_id.set(e.target.checked))
                                }
                            )
                            "ID"
                        </label>
                        <label class=(MENU_ITEM)>
                            checkbox(
                                attrs: attributes! {
                                    :checked=$(show_name.get())
                                    @change=$(|e: Event| show_name.set(e.target.checked))
                                }
                            )
                            "Name"
                        </label>
                        <label class=(MENU_ITEM)>
                            checkbox(
                                attrs: attributes! {
                                    :checked=$(show_link.get())
                                    @change=$(|e: Event| show_link.set(e.target.checked))
                                }
                            )
                            "Link"
                        </label>
                        <label class=(MENU_ITEM)>
                            checkbox(
                                attrs: attributes! {
                                    :checked=$(show_status.get())
                                    @change=$(|e: Event| show_status.set(e.target.checked))
                                }
                            )
                            "Status"
                        </label>
                        <label class=(MENU_ITEM)>
                            checkbox(
                                attrs: attributes! {
                                    :checked=$(show_prefix.get())
                                    @change=$(|e: Event| show_prefix.set(e.target.checked))
                                }
                            )
                            "Prefix zeros"
                        </label>
                    )
                )
                button(
                    attrs: attributes! {
                        type="button"
                        @click=$(|_e: Event| {
                            editing.set(false);
                            f_id.set("".to_owned());
                            f_name.set("".to_owned());
                            f_link.set("".to_owned());
                            f_prefix.set("0".to_owned());
                            f_enabled.set(true);
                            f_error.set("".to_owned());
                            form_open.set(true);
                        })
                    },
                    icon(
                        data: iconify_icon!("lucide:plus"),
                        attrs: attributes! { class="size-4" }
                    )
                    "Add link"
                )
            </div>
        </div>

        <div class="overflow-hidden rounded-md border">
            if loaded.is_err() {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: "Couldn't load links",
                    description: Some(load_error.as_str()),
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! { type="button" @click=$(|_e: Event| version.increment()) },
                        "Try again"
                    )
                )
            } else {
                table(
                    table_header(
                        table_row(
                            table_head(
                                attrs: attributes! { :hidden=$(!show_id.get()) },
                                "ID"
                            )
                            table_head(
                                attrs: attributes! { :hidden=$(!show_name.get()) },
                                "Name"
                            )
                            table_head(
                                attrs: attributes! { :hidden=$(!show_link.get()) },
                                "Link"
                            )
                            table_head(
                                attrs: attributes! { :hidden=$(!show_status.get()) },
                                "Status"
                            )
                            table_head(
                                attrs: attributes! { :hidden=$(!show_prefix.get()) },
                                "Prefix zeros"
                            )
                            table_head(
                                attrs: attributes! { class="w-12" },
                                <span class="sr-only">"Actions"</span>
                            )
                        )
                    )
                    table_body(
                        attrs: attributes! { class="filter-list" },
                        #[key(row.id.clone())]
                        for row in rows {
                            let id = row.id.clone();
                            let name = row.name.clone();
                            let link = row.link.clone();
                            let prefix = row.prefix_zeros.to_string();
                            let enabled = row.enabled;
                            let haystack = row.haystack.clone();
                            let menu = element_id(cx);
                            table_row(
                                attrs: attributes! { :hidden=$(!haystack.contains(query.trim())) },
                                table_cell(
                                    attrs: attributes! { :hidden=$(!show_id.get()) },
                                    <div class="flex items-center gap-1">
                                        <span class="font-mono font-medium">(&row.id)</span>
                                        copy_button(
                                            text: &row.short_url,
                                            label: "Copy short link",
                                            size: CopySize::Xs
                                        )
                                    </div>
                                )
                                table_cell(
                                    attrs: attributes! { :hidden=$(!show_name.get()) },
                                    if row.name.is_empty() {
                                        <span class="text-muted-foreground">"—"</span>
                                    } else {
                                        (&row.name)
                                    }
                                )
                                table_cell(
                                    attrs: attributes! { :hidden=$(!show_link.get()) },
                                    <span
                                        class="block max-w-[240px] truncate"
                                        title=(&row.link)
                                    >
                                        (&row.link)
                                    </span>
                                )
                                table_cell(
                                    attrs: attributes! { :hidden=$(!show_status.get()) },
                                    if row.enabled {
                                        badge(variant: BadgeVariant::Secondary, "Enabled")
                                    } else {
                                        badge(variant: BadgeVariant::Outline, "Disabled")
                                    }
                                )
                                table_cell(
                                    attrs: attributes! { :hidden=$(!show_prefix.get()) },
                                    (row.prefix_zeros)
                                )
                                table_cell(
                                    attrs: attributes! { class="text-right" },
                                    dropdown_menu(
                                        dropdown_menu_trigger(
                                            target: &menu,
                                            attrs: attributes! {
                                                aria-label="Row actions"
                                                class=(topcoat::view::class!(
                                                    button_variants(ButtonVariant::Ghost, ButtonSize::Icon),
                                                    "[&]:size-8",
                                                ))
                                            },
                                            icon(
                                                data: iconify_icon!("lucide:ellipsis"),
                                                attrs: attributes! { class="size-4" }
                                            )
                                        )
                                        dropdown_menu_content(
                                            id: &menu,
                                            align: FloatingAlign::End,
                                            attrs: attributes! { class="w-40" },
                                            dropdown_menu_item(
                                                close: Some(&menu),
                                                attrs: attributes! {
                                                    @click=$(|_e: Event| {
                                                        editing.set(true);
                                                        f_id.set(id.clone());
                                                        f_name.set(name.clone());
                                                        f_link.set(link.clone());
                                                        f_prefix.set(prefix.clone());
                                                        f_enabled.set(enabled);
                                                        f_error.set("".to_owned());
                                                        form_open.set(true);
                                                    })
                                                },
                                                icon(data: iconify_icon!("lucide:pencil"))
                                                "Edit"
                                            )
                                            dropdown_menu_item(
                                                close: Some(&menu),
                                                attrs: attributes! {
                                                    class="text-destructive hover:bg-destructive/10"
                                                    @click=$(|_e: Event| {
                                                        d_id.set(id.clone());
                                                        delete_open.set(true);
                                                    })
                                                },
                                                icon(data: iconify_icon!("lucide:trash-2"))
                                                "Delete"
                                            )
                                        )
                                    )
                                )
                            )
                        }
                    )
                    table_body(
                        attrs: attributes! { class="filter-empty" },
                        table_row(
                            table_cell(
                                attrs: attributes! {
                                    colspan="6"
                                    class="h-24 text-center text-muted-foreground"
                                },
                                "No links found."
                            )
                        )
                    )
                )
            }
        </div>
    </div>

    // ---------------- Add / edit ----------------
    dialog(
        open: $(form_open.get()),
        attrs: attributes! {
            id="link-form-dialog"
            aria-labelledby="link-form-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                form_open.set(false);
            })
            @click=$(|e: Event| if e.target.id == "link-form-dialog" {
                form_open.set(false);
            })
        },
        dialog_content(
            attrs: attributes! { class="max-h-[90svh] overflow-y-auto sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="link-form-title" },
                    <span :hidden=$(editing.get())>"Add link"</span>
                    <span :hidden=$(!editing.get())>"Edit link"</span>
                )
                dialog_description(
                    <span :hidden=$(editing.get())>
                        "Create a new short link entry."
                    </span>
                    <span :hidden=$(!editing.get())>
                        "Update settings for "
                        <span class="font-mono">$(f_id.get())</span>
                        "."
                    </span>
                )
            )
            <form
                id="link-form"
                class="flex flex-col gap-3"
                @submit=$(|e: Event| {
                    e.prevent_default();
                    if !editing.get() {
                        if f_id.get().trim().is_empty() {
                            f_error.set("ID is required".to_owned());
                        } else if f_link.get().trim().is_empty() {
                            f_error.set("Link URL is required".to_owned());
                        } else {
                            f_error.set("".to_owned());
                            form_open.set(false);
                            confirm_open.set(true);
                        }
                    } else if f_link.get().trim().is_empty() {
                        f_error.set("Link URL is required".to_owned());
                    } else {
                        f_error.set("".to_owned());
                        form_open.set(false);
                        confirm_open.set(true);
                    }
                })
            >
                <div class="flex flex-col gap-1.5">
                    label(attrs: attributes! { for="link-id" }, "ID")
                    input(
                        attrs: attributes! {
                            id="link-id"
                            class="font-mono"
                            placeholder="short-id"
                            autocomplete="off"
                            spellcheck="false"
                            maxlength=(&id_max)
                            :disabled=$(editing.get())
                            :value=$(f_id.get())
                            @input=$(|e: Event| f_id.set(e.target.value))
                        }
                    )
                </div>
                <div class="flex flex-col gap-1.5">
                    label(attrs: attributes! { for="link-name" }, "Name")
                    input(
                        attrs: attributes! {
                            id="link-name"
                            placeholder="Optional label"
                            autocomplete="off"
                            maxlength=(&name_max)
                            :value=$(f_name.get())
                            @input=$(|e: Event| f_name.set(e.target.value))
                        }
                    )
                </div>
                <div class="flex flex-col gap-1.5">
                    label(attrs: attributes! { for="link-url" }, "Link")
                    input(
                        attrs: attributes! {
                            id="link-url"
                            placeholder="https://example.com or path with {0}"
                            autocomplete="off"
                            spellcheck="false"
                            :value=$(f_link.get())
                            @input=$(|e: Event| f_link.set(e.target.value))
                        }
                    )
                </div>
                <div class="flex flex-col gap-1.5">
                    label(attrs: attributes! { for="link-prefix" }, "Prefix zeros")
                    input(
                        attrs: attributes! {
                            id="link-prefix"
                            type="number"
                            min="0"
                            max=(&prefix_max)
                            step="1"
                            :value=$(f_prefix.get())
                            @input=$(|e: Event| f_prefix.set(e.target.value))
                        }
                    )
                </div>
                <label class="flex items-center gap-2 text-sm">
                    checkbox(
                        attrs: attributes! {
                            :checked=$(f_enabled.get())
                            @change=$(|e: Event| f_enabled.set(e.target.checked))
                        }
                    )
                    "Enabled"
                </label>
                <p
                    class="text-sm text-destructive"
                    role="alert"
                    :hidden=$(f_error.get().is_empty())
                >
                    $(f_error.get())
                </p>
            </form>
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { type="button" @click=$(|_e: Event| form_open.set(false)) },
                    "Cancel"
                )
                button(attrs: attributes! { type="submit" form="link-form" }, "Save")
            )
        )
    )

    // ---------------- Confirm save ----------------
    dialog(
        open: $(confirm_open.get()),
        attrs: attributes! {
            id="link-confirm-dialog"
            role="alertdialog"
            aria-labelledby="link-confirm-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !saving.get() {
                    confirm_open.set(false);
                    form_open.set(true);
                }
            })
        },
        dialog_content(
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="link-confirm-title" },
                    <span :hidden=$(editing.get())>"Create link?"</span>
                    <span :hidden=$(!editing.get())>"Save changes?"</span>
                )
                dialog_description(
                    <span :hidden=$(editing.get())>"This will create short link "</span>
                    <span :hidden=$(!editing.get())>
                        "This will update short link "
                    </span>
                    <span class="font-mono text-foreground">
                        $(f_id.get().trim().to_owned())
                    </span>
                    "."
                )
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(saving.get())
                        @click=$(|_e: Event| {
                            confirm_open.set(false);
                            form_open.set(true);
                        })
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        :disabled=$(saving.get())
                        @click=$(async |_e: Event| {
                            saving.set(true);
                            let is_edit = editing.get();
                            let result = if is_edit {
                                update_link(
                                    f_id.get(),
                                    f_name.get(),
                                    f_link.get(),
                                    f_prefix.get(),
                                    f_enabled.get(),
                                ).await
                            } else {
                                create_link(
                                    f_id.get(),
                                    f_name.get(),
                                    f_link.get(),
                                    f_prefix.get(),
                                    f_enabled.get(),
                                ).await
                            };
                            saving.set(false);
                            confirm_open.set(false);
                            if result.is_ok() {
                                let id = result.unwrap();
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: if is_edit {
                                            "Link updated".to_owned()
                                        } else {
                                            "Link created".to_owned()
                                        },
                                        description: id,
                                    },
                                );
                                version.increment();
                            } else {
                                let message = result.unwrap_err();
                                f_error.set(message.clone());
                                form_open.set(true);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: if is_edit {
                                            "Could not update link".to_owned()
                                        } else {
                                            "Could not create link".to_owned()
                                        },
                                        description: message,
                                    },
                                );
                            }
                        })
                    },
                    <span class="contents" :hidden=$(!saving.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    "Confirm"
                )
            )
        )
    )

    // ---------------- Delete ----------------
    dialog(
        open: $(delete_open.get()),
        attrs: attributes! {
            id="delete-link-dialog"
            role="alertdialog"
            aria-labelledby="delete-link-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !deleting.get() {
                    delete_open.set(false);
                }
            })
        },
        dialog_content(
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="delete-link-title" },
                    "Delete link?"
                )
                dialog_description(
                    "This permanently deletes "
                    <span class="font-mono text-foreground">$(d_id.get())</span>
                    ". This cannot be undone."
                )
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(deleting.get())
                        @click=$(|_e: Event| delete_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(deleting.get())
                        @click=$(async |_e: Event| {
                            deleting.set(true);
                            let result = delete_link(d_id.get()).await;
                            deleting.set(false);
                            delete_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Link deleted".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not delete link".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    <span class="contents" :hidden=$(!deleting.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    "Delete"
                )
            )
        )
    )
})
}
