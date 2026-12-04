//! Sticky top bar: brand, account popover, theme menu.
//!
//! Theme changes and sign-out are plain form POSTs (no client code).

use topcoat::{
  Result,
  context::Cx,
  icon::{icon, iconify::iconify_icon},
  router::{href, request::original_uri},
  view::{View, attributes, component, element_id, view},
};

use super::badge::{BadgeVariant, badge};
use super::button::{ButtonSize, ButtonVariant, button, button_variants};
use super::dropdown_menu::{dropdown_menu, dropdown_menu_content, dropdown_menu_trigger};
use super::floating::FloatingAlign;
use super::popover::{popover, popover_content, popover_trigger};
use super::separator::{SeparatorOrientation, separator};
use crate::features::auth::User;
use crate::features::theme::{Theme, theme};

const MENU_ITEM: &str = "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm \
  whitespace-nowrap outline-none hover:bg-foreground/5 focus-visible:bg-foreground/5 \
  active:bg-foreground/10 disabled:pointer-events-none disabled:opacity-50 \
  [&_svg]:size-4 [&_svg]:shrink-0";

const FIELD_LABEL: &str = "text-xs font-medium tracking-wide text-muted-foreground uppercase";

#[component]
pub async fn app_header(cx: &Cx, user: Option<&User>) -> Result<impl View> {
  let current = theme(cx);
  let uri = original_uri(cx);
  let return_to = uri
    .path_and_query()
    .map_or_else(|| "/".to_owned(), ToString::to_string);
  let theme_menu = element_id(cx);
  let account_menu = element_id(cx);

  Ok(view! {
    <header
        class="sticky top-0 z-50 w-full border-b border-border bg-background/95 backdrop-blur supports-[backdrop-filter]:bg-background/60"
    >
        <div class="mx-auto flex h-14 max-w-5xl items-center gap-3 px-4">
            <a href="/" class="flex items-center gap-2 font-semibold tracking-tight">
                icon(
                    data: iconify_icon!("lucide:link"),
                    attrs: attributes! { class="size-5" }
                )
                <span>"Links Tool"</span>
            </a>

            <div class="flex-1"></div>

            <nav class="flex items-center gap-2">
                if let Some(user) = user {
                    popover(
                        popover_trigger(
                            target: &account_menu,
                            attrs: attributes! {
                                aria-label="Account menu"
                                class=(button_variants(
                                    ButtonVariant::Ghost,
                                    ButtonSize::Icon,
                                ))
                            },
                            icon(
                                data: iconify_icon!("lucide:user"),
                                attrs: attributes! { class="size-4" }
                            )
                        )
                        popover_content(
                            id: &account_menu,
                            align: FloatingAlign::End,
                            attrs: attributes! { class="w-72 p-4" },
                            <div class="flex flex-col gap-3">
                                <div class="flex flex-col gap-1">
                                    <p class=(FIELD_LABEL)>"Name"</p>
                                    <p class="leading-none font-medium">(&user.name)</p>
                                </div>
                                separator()
                                <div class="flex flex-col gap-1">
                                    <p class=(FIELD_LABEL)>"Email"</p>
                                    <p class="text-sm break-all">(&user.email)</p>
                                </div>
                                <div class="flex flex-col gap-1">
                                    <p class=(FIELD_LABEL)>"Role"</p>
                                    badge(
                                        variant: BadgeVariant::Secondary,
                                        attrs: attributes! { class="w-fit capitalize" },
                                        (&user.role)
                                    )
                                </div>
                                <div class="flex flex-col gap-1">
                                    <p class=(FIELD_LABEL)>"Email verified"</p>
                                    <div class="flex items-center gap-2 text-sm">
                                        if user.email_verified {
                                            icon(
                                                data: iconify_icon!("lucide:circle-check"),
                                                attrs: attributes! { class="size-4 text-primary" }
                                            )
                                            <span>"Verified"</span>
                                        } else {
                                            icon(
                                                data: iconify_icon!("lucide:circle-x"),
                                                attrs: attributes! { class="size-4 text-muted-foreground" }
                                            )
                                            <span class="text-muted-foreground">
                                                "Not verified yet"
                                            </span>
                                        }
                                    </div>
                                </div>
                                separator()
                                <form
                                    method="post"
                                    action=(href!(crate::features::auth::sign_out))
                                >
                                    button(
                                        variant: ButtonVariant::Outline,
                                        attrs: attributes! { type="submit" class="w-full" },
                                        "Sign out"
                                    )
                                </form>
                            </div>
                        )
                    )
                }
                separator(
                    orientation: SeparatorOrientation::Vertical,
                    attrs: attributes! { class="mx-1 h-6" }
                )
                dropdown_menu(
                    dropdown_menu_trigger(
                        target: &theme_menu,
                        attrs: attributes! {
                            aria-label="Toggle theme"
                            class=(button_variants(
                                ButtonVariant::Ghost,
                                ButtonSize::Icon,
                            ))
                        },
                        match current {
                            Theme::Dark => {
                                icon(
                                    data: iconify_icon!("lucide:moon"),
                                    attrs: attributes! { class="size-4" }
                                )
                            }
                            Theme::Light => {
                                icon(
                                    data: iconify_icon!("lucide:sun"),
                                    attrs: attributes! { class="size-4" }
                                )
                            }
                            Theme::System => {
                                icon(
                                    data: iconify_icon!("lucide:monitor"),
                                    attrs: attributes! { class="size-4" }
                                )
                            }
                        }
                    )
                    dropdown_menu_content(
                        id: &theme_menu,
                        align: FloatingAlign::End,
                        <form
                            method="post"
                            action=(href!(crate::features::theme::set_theme))
                        >
                            <input type="hidden" name="return_to" value=(&return_to)>
                            for option in [Theme::Light, Theme::Dark, Theme::System] {
                                <button
                                    type="submit"
                                    name="theme"
                                    value=(option.slug())
                                    class=(MENU_ITEM)
                                    aria-pressed=(if option == current {
                                        "true"
                                    } else {
                                        "false"
                                    })
                                >
                                    match option {
                                        Theme::System => {
                                            icon(data: iconify_icon!("lucide:monitor"))
                                        }
                                        Theme::Light => {
                                            icon(data: iconify_icon!("lucide:sun"))
                                        }
                                        Theme::Dark => {
                                            icon(data: iconify_icon!("lucide:moon"))
                                        }
                                    }
                                    (option.label())
                                    if option == current {
                                        <span class="ml-auto pl-4 text-muted-foreground">
                                            "✓"
                                        </span>
                                    }
                                </button>
                            }
                        </form>
                    )
                )
            </nav>
        </div>
    </header>
})
}
