//! Signed-out and non-admin screens.
//!
//! Sign-in is plain HTML: OAuth buttons are links to `/api/auth/{provider}`,
//! and the email/password form posts to `/api/auth/sign-in`. Errors come back
//! as `/?error=<code>` and are shown above the submit button.

use topcoat::{
  Result,
  context::Cx,
  icon::{icon, iconify::iconify_icon},
  router::href,
  runtime::{Event, signal},
  view::{View, attributes, component, view},
};

use super::button::{ButtonSize, ButtonVariant, button, button_variants};
use super::card::{card, card_content, card_description, card_header, card_title};
use super::input::input;
use super::label::label;
use super::separator::separator;
use crate::features::auth::User;
use crate::features::auth::oauth::{Provider, enabled_providers};

/// Official Google "G" / GitHub mark (Lucide ships no brand icons).
#[component]
pub async fn brand_icon(cx: &Cx, provider: Provider) -> Result<impl View> {
  Ok(view! {
    match provider {
        Provider::Google => {
            <svg
                viewBox="0 0 48 48"
                class="size-4"
                aria-hidden="true"
                focusable="false"
            >
                <path
                    fill="#EA4335"
                    d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
                ></path>
                <path
                    fill="#4285F4"
                    d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
                ></path>
                <path
                    fill="#FBBC05"
                    d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
                ></path>
                <path
                    fill="#34A853"
                    d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
                ></path>
            </svg>
        }
        Provider::Github => {
            <svg
                viewBox="0 0 24 24"
                fill="currentColor"
                class="size-4"
                aria-hidden="true"
                focusable="false"
            >
                <path
                    d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"
                ></path>
            </svg>
        }
    }
})
}

fn provider_label(provider: Provider) -> &'static str {
  match provider {
    Provider::Google => "Continue with Google",
    Provider::Github => "Continue with GitHub",
  }
}

/// OAuth buttons plus the email/password form.
#[component]
pub async fn sign_in_card(cx: &Cx, error: Option<&str>, email: &str) -> Result<impl View> {
  let providers = enabled_providers(cx);
  let pending = signal(cx, || false);

  Ok(view! {
    card(
        attrs: attributes! { class="rise mx-auto max-w-md" },
        card_header(
            card_title("Sign in")
            card_description("Sign in with an admin account to manage short links.")
        )
        card_content(
            <div class="flex flex-col gap-4">
                for provider in providers.iter().copied() {
                    <a
                        href=(format!("/api/auth/{}", provider.slug()))
                        class=(topcoat::view::class!(
                            button_variants(ButtonVariant::Outline, ButtonSize::Md),
                            "w-full",
                        ))
                    >
                        brand_icon(provider: provider)
                        (provider_label(provider))
                    </a>
                }

                if !providers.is_empty() {
                    <div class="relative">
                        separator()
                        <span
                            class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 bg-card px-2 text-xs text-muted-foreground"
                        >
                            "or"
                        </span>
                    </div>
                }

                <form
                    method="post"
                    action=(href!(crate::features::auth::sign_in))
                    class="flex flex-col gap-4"
                    @submit=$(|_e: Event| pending.set(true))
                >
                    <div class="flex flex-col gap-2">
                        label(attrs: attributes! { for="email" }, "Email")
                        input(
                            attrs: attributes! {
                                id="email"
                                name="email"
                                type="email"
                                autocomplete="email"
                                required=""
                                value=(email)
                            }
                        )
                    </div>
                    <div class="flex flex-col gap-2">
                        label(attrs: attributes! { for="password" }, "Password")
                        input(
                            attrs: attributes! {
                                id="password"
                                name="password"
                                type="password"
                                autocomplete="current-password"
                                required=""
                            }
                        )
                    </div>
                    if let Some(error) = error {
                        <p class="text-sm text-destructive" role="alert">(error)</p>
                    }
                    button(
                        attrs: attributes! { type="submit" class="w-full" :disabled=$(pending.get()) },
                        <span class="contents" :hidden=$(!pending.get())>
                            icon(
                                data: iconify_icon!("lucide:loader-circle"),
                                attrs: attributes! { class="size-4 animate-spin" }
                            )
                            "Signing in…"
                        </span>
                        <span class="contents" :hidden=$(pending.get())>"Sign in"</span>
                    )
                </form>
            </div>
        )
    )
})
}

/// Signed in, but without the admin role.
#[component]
pub async fn no_access(cx: &Cx, user: &User) -> Result<impl View> {
  Ok(view! {
    card(
        attrs: attributes! { class="rise mx-auto max-w-md" },
        card_header(
            card_title("Access denied")
            card_description(
                "Your account ("
                <span class="font-medium text-foreground">(&user.email)</span>
                ") does not have permission to manage links. An admin role is required."
            )
        )
    )
})
}
