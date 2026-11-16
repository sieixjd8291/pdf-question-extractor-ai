//! Official-domain-validated Supabase Auth Modal (`AuthModal.tsx` port).

use crate::icons::{Icon, IconKind};
use crate::supabase::use_auth;
use leptos::prelude::*;
use pdf_studio_core::email_validation::validate_official_email;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    SignIn,
    SignUp,
    Forgot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthStep {
    Form,
    LinkSent,
}

#[component]
pub fn AuthModal(
    is_open: RwSignal<bool>,
    #[prop(default = AuthMode::SignIn)] initial_mode: AuthMode,
    on_close: Callback<()>,
) -> impl IntoView {
    let auth = use_auth();
    let mode = RwSignal::new(initial_mode);
    let step = RwSignal::new(AuthStep::Form);
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let show_password = RwSignal::new(false);
    let time_left = RwSignal::new(180u32);
    let error_msg = RwSignal::new(Option::<String>::None);
    let success_msg = RwSignal::new(Option::<String>::None);
    let loading = RwSignal::new(false);

    Effect::new(move |_| {
        if is_open.get() {
            mode.set(initial_mode);
            step.set(AuthStep::Form);
            error_msg.set(None);
            success_msg.set(None);
            time_left.set(180);
            loading.set(false);
        }
    });

    // Auto-close once user session becomes active
    Effect::new(move |_| {
        if is_open.get() && auth.user.get().is_some() {
            on_close.run(());
        }
    });

    let start_countdown = move || {
        time_left.set(180);
        if let Some(win) = web_sys::window() {
            let interval_id = std::rc::Rc::new(std::cell::Cell::new(0i32));
            let id_clone = interval_id.clone();
            let win_clone = win.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                if !is_open.get_untracked() || step.get_untracked() != AuthStep::LinkSent {
                    win_clone.clear_interval_with_handle(id_clone.get());
                    return;
                }
                let prev = time_left.get_untracked();
                if prev <= 1 {
                    time_left.set(0);
                    win_clone.clear_interval_with_handle(id_clone.get());
                } else {
                    time_left.set(prev - 1);
                }
            });
            if let Ok(id) = win.set_interval_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                1000,
            ) {
                interval_id.set(id);
            }
            cb.forget();
        }
    };

    let on_submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        error_msg.set(None);
        success_msg.set(None);

        let mail = email.get();
        let pass = password.get();
        let validation = validate_official_email(&mail);
        if !validation.valid {
            error_msg.set(Some(validation.reason.unwrap_or_else(|| {
                "Please provide an approved official email address.".to_string()
            })));
            return;
        }

        let current_mode = mode.get();
        loading.set(true);

        wasm_bindgen_futures::spawn_local(async move {
            let res = match current_mode {
                AuthMode::Forgot => auth.send_password_reset(&mail).await.map(|_| {
                    success_msg.set(Some(format!(
                        "Password reset link sent to {}. Please check your inbox.",
                        mail.trim()
                    )));
                }),
                AuthMode::SignIn => auth.sign_in_with_email(&mail, &pass).await.map(|_| {
                    success_msg.set(Some("Signed in successfully!".to_string()));
                    on_close.run(());
                }),
                AuthMode::SignUp => auth.start_otp_sign_up(&mail, &pass).await.map(|immediate| {
                    if immediate {
                        success_msg.set(Some("Account created — you are signed in!".to_string()));
                        on_close.run(());
                    } else {
                        step.set(AuthStep::LinkSent);
                        start_countdown();
                        success_msg.set(Some(format!(
                            "A confirmation link was sent to {}. Open that email and click the link to activate your account.",
                            mail.trim()
                        )));
                    }
                }),
            };
            if let Err(err) = res {
                error_msg.set(Some(err));
            }
            loading.set(false);
        });
    };

    let on_resend = move |_| {
        error_msg.set(None);
        success_msg.set(None);
        loading.set(true);
        let mail = email.get();
        let pass = password.get();
        wasm_bindgen_futures::spawn_local(async move {
            match auth.start_otp_sign_up(&mail, &pass).await {
                Ok(_) => {
                    start_countdown();
                    success_msg.set(Some(format!(
                        "A new confirmation link has been sent to {}.",
                        mail.trim()
                    )));
                }
                Err(e) => error_msg.set(Some(e)),
            }
            loading.set(false);
        });
    };

    let on_google = move |_| {
        error_msg.set(None);
        if let Err(e) = auth.sign_in_with_google() {
            error_msg.set(Some(e));
        }
    };

    view! {
        {move || {
            if !is_open.get() {
                return None;
            }
            let head_icon = if step.get() == AuthStep::LinkSent {
                IconKind::Mail
            } else if mode.get() == AuthMode::SignUp {
                IconKind::UserPlus
            } else {
                IconKind::LogIn
            };
            let head_title = if step.get() == AuthStep::LinkSent {
                "Confirm Your Email"
            } else {
                match mode.get() {
                    AuthMode::SignUp => "Create Account",
                    AuthMode::Forgot => "Reset Your Password",
                    AuthMode::SignIn => "Sign In",
                }
            };
            let head_sub = if step.get() == AuthStep::LinkSent {
                "Click the link we emailed you to activate your account and sign in"
            } else {
                match mode.get() {
                    AuthMode::SignUp => "Pick an email and password — we'll email you a confirmation link",
                    AuthMode::Forgot => "We will send a secure password reset link to your email",
                    AuthMode::SignIn => "Sign in to access your saved LaTeX projects and cloud workspace",
                }
            };

            Some(view! {
                <div
                    class="modal-backdrop"
                    role="dialog"
                    aria-modal="true"
                    aria-labelledby="auth-modal-title"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() && !loading.get() {
                            on_close.run(());
                        }
                    }
                >
                    <div
                        class="modal-panel sm auth-modal-panel"
                        style="max-width: 440px; width: 92%;"
                        on:click=move |ev| ev.stop_propagation()
                    >
                        <div class="modal-header" style="padding: 16px 20px; border-bottom: 1px solid var(--line);">
                            <div class="modal-heading" style="display: flex; align-items: center; gap: 10px;">
                                <div style="width: 34px; height: 34px; border-radius: 8px; background: var(--accent-soft); color: var(--accent); display: grid; place-items: center;">
                                    <Icon kind=head_icon size=18 />
                                </div>
                                <div>
                                    <h2 id="auth-modal-title" style="font-size: 16px; font-weight: 600; margin: 0;">
                                        {head_title}
                                    </h2>
                                    <span style="font-size: 12px; color: var(--secondary);">{head_sub}</span>
                                </div>
                            </div>
                            <button
                                type="button"
                                class="icon-button"
                                disabled=move || loading.get()
                                aria-label="Close dialog"
                                on:click=move |_| on_close.run(())
                            >
                                <Icon kind=IconKind::X size=16 />
                            </button>
                        </div>

                        {move || {
                            if mode.get() != AuthMode::Forgot && step.get() == AuthStep::Form {
                                Some(view! {
                                    <div style="display: flex; border-bottom: 1px solid var(--line); background: var(--surface);">
                                        <button
                                            type="button"
                                            id="auth-tab-signin"
                                            style=move || format!(
                                                "flex:1;padding:10px 14px;background:none;border:none;border-bottom:{};color:{};font-weight:{};font-size:13px;cursor:pointer;",
                                                if mode.get() == AuthMode::SignIn { "2px solid var(--accent)" } else { "2px solid transparent" },
                                                if mode.get() == AuthMode::SignIn { "var(--accent)" } else { "var(--secondary)" },
                                                if mode.get() == AuthMode::SignIn { 600 } else { 500 },
                                            )
                                            on:click=move |_| {
                                                mode.set(AuthMode::SignIn);
                                                error_msg.set(None);
                                                success_msg.set(None);
                                            }
                                        >
                                            "Sign In"
                                        </button>
                                        <button
                                            type="button"
                                            id="auth-tab-signup"
                                            style=move || format!(
                                                "flex:1;padding:10px 14px;background:none;border:none;border-bottom:{};color:{};font-weight:{};font-size:13px;cursor:pointer;",
                                                if mode.get() == AuthMode::SignUp { "2px solid var(--accent)" } else { "2px solid transparent" },
                                                if mode.get() == AuthMode::SignUp { "var(--accent)" } else { "var(--secondary)" },
                                                if mode.get() == AuthMode::SignUp { 600 } else { 500 },
                                            )
                                            on:click=move |_| {
                                                mode.set(AuthMode::SignUp);
                                                error_msg.set(None);
                                                success_msg.set(None);
                                            }
                                        >
                                            "Create Account"
                                        </button>
                                    </div>
                                })
                            } else {
                                None
                            }
                        }}

                        <div class="modal-body" style="padding: 20px;">
                            {move || error_msg.get().map(|err| view! {
                                <div
                                    id="auth-error-banner"
                                    style="margin-bottom:14px;padding:8px 12px;border-radius:var(--r-sm);background:rgba(239,68,68,0.1);border:1px solid rgba(239,68,68,0.25);color:#dc2626;font-size:12px;line-height:1.4;display:flex;align-items:flex-start;gap:8px;"
                                >
                                    <Icon kind=IconKind::AlertCircle size=15 />
                                    <span>{err}</span>
                                </div>
                            })}

                            {move || success_msg.get().map(|ok| view! {
                                <div
                                    id="auth-success-banner"
                                    style="margin-bottom:14px;padding:8px 12px;border-radius:var(--r-sm);background:rgba(16,185,129,0.1);border:1px solid rgba(16,185,129,0.25);color:#059669;font-size:12px;line-height:1.4;display:flex;align-items:flex-start;gap:8px;"
                                >
                                    <Icon kind=IconKind::CheckCircle2 size=15 />
                                    <span>{ok}</span>
                                </div>
                            })}

                            {move || {
                                if step.get() == AuthStep::LinkSent {
                                    let secs = time_left.get();
                                    view! {
                                        <div style="display:flex;flex-direction:column;gap:14px;">
                                            <div style="background:var(--surface-sunken);padding:10px 12px;border-radius:var(--r-sm);border:1px solid var(--line);">
                                                <div style="font-size:12px;color:var(--secondary);margin-bottom:2px;">"Link sent to:"</div>
                                                <div style="font-size:13px;font-weight:600;color:var(--primary);word-break:break-all;">{email.get()}</div>
                                            </div>
                                            <div style="display:flex;align-items:flex-start;gap:8px;font-size:12.5px;color:var(--secondary);line-height:1.5;">
                                                <Icon kind=IconKind::Mail size=15 />
                                                <span>"Open the email and click the confirmation link — your account activates and you are signed in automatically."</span>
                                            </div>
                                            <div style="display:flex;justify-content:space-between;align-items:center;">
                                                <span style="font-size:11.5px;color:var(--secondary);display:flex;align-items:center;gap:5px;">
                                                    <Icon kind=IconKind::Clock size=13 />
                                                    {if secs > 0 {
                                                        format!("Link valid for {}:{:02}", secs / 60, secs % 60)
                                                    } else {
                                                        "Link expired — resend for a fresh one".to_string()
                                                    }}
                                                </span>
                                                <button
                                                    type="button"
                                                    class="btn quiet btn-sm"
                                                    disabled=move || loading.get()
                                                    on:click=on_resend
                                                >
                                                    "Resend Link"
                                                </button>
                                            </div>
                                            <button
                                                type="button"
                                                class="btn quiet btn-sm"
                                                on:click=move |_| {
                                                    step.set(AuthStep::Form);
                                                    error_msg.set(None);
                                                    success_msg.set(None);
                                                }
                                            >
                                                "Back to Sign In / Sign Up"
                                            </button>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div>
                                            {move || (mode.get() != AuthMode::Forgot).then(|| view! {
                                                <div style="margin-bottom: 14px;">
                                                    <button
                                                        type="button"
                                                        id="btn-google-signin"
                                                        class="btn secondary"
                                                        style="width:100%;justify-content:center;gap:10px;"
                                                        disabled=move || loading.get()
                                                        on:click=on_google
                                                    >
                                                        <span>"Continue with Google"</span>
                                                    </button>
                                                    <div style="display:flex;align-items:center;gap:12px;margin:14px 0;color:var(--secondary);font-size:12px;">
                                                        <div style="flex:1;height:1px;background:var(--line);" />
                                                        <span>"or with email & password"</span>
                                                        <div style="flex:1;height:1px;background:var(--line);" />
                                                    </div>
                                                </div>
                                            })}

                                            <form on:submit=on_submit style="display:flex;flex-direction:column;gap:14px;">
                                                <div>
                                                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;">
                                                        <label for="auth-email-input" style="font-size:12.5px;font-weight:600;color:var(--primary);">
                                                            "Official Email Address"
                                                        </label>
                                                        {move || {
                                                            let raw = email.get();
                                                            if raw.trim().is_empty() {
                                                                None
                                                            } else {
                                                                let v = validate_official_email(&raw);
                                                                let color = if v.valid { "#10b981" } else { "#ef4444" };
                                                                let label = if v.valid {
                                                                    v.provider_name.unwrap_or_else(|| "Approved Domain".to_string())
                                                                } else {
                                                                    "Restricted Domain".to_string()
                                                                };
                                                                Some(view! {
                                                                    <span style=format!("font-size:11px;display:flex;align-items:center;gap:4px;color:{color};")>
                                                                        <Icon kind=if v.valid { IconKind::CheckCircle2 } else { IconKind::AlertCircle } size=12 />
                                                                        <span>{label}</span>
                                                                    </span>
                                                                })
                                                            }
                                                        }}
                                                    </div>
                                                    <input
                                                        id="auth-email-input"
                                                        type="email"
                                                        required
                                                        placeholder="name@university.edu or @gmail.com"
                                                        prop:value=move || email.get()
                                                        on:input=move |ev| {
                                                            email.set(event_target_value(&ev));
                                                            error_msg.set(None);
                                                        }
                                                        style="width:100%;"
                                                    />
                                                    <div style="margin-top:6px;padding:6px 8px;border-radius:var(--r-sm);background:var(--surface-sunken);border:1px solid var(--line);font-size:11px;color:var(--secondary);display:flex;align-items:flex-start;gap:6px;line-height:1.4;">
                                                        <Icon kind=IconKind::ShieldCheck size=14 />
                                                        <span>"Only verified domains allowed: Gmail, Outlook, Proton, iCloud, or official academic .edu / .ac domains."</span>
                                                    </div>
                                                </div>

                                                {move || (mode.get() != AuthMode::Forgot).then(|| view! {
                                                    <div>
                                                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;">
                                                            <label for="auth-password-input" style="font-size:12.5px;font-weight:600;color:var(--primary);">
                                                                "Password"
                                                            </label>
                                                            {(mode.get() == AuthMode::SignIn).then(|| view! {
                                                                <button
                                                                    type="button"
                                                                    style="background:none;border:none;padding:0;font-size:11.5px;color:var(--accent);cursor:pointer;text-decoration:underline;"
                                                                    on:click=move |_| {
                                                                        mode.set(AuthMode::Forgot);
                                                                        error_msg.set(None);
                                                                        success_msg.set(None);
                                                                    }
                                                                >
                                                                    "Forgot password?"
                                                                </button>
                                                            })}
                                                        </div>
                                                        <div style="display:flex;gap:6px;">
                                                            <input
                                                                id="auth-password-input"
                                                                type=move || if show_password.get() { "text" } else { "password" }
                                                                required
                                                                placeholder=move || if mode.get() == AuthMode::SignUp { "At least 6 characters" } else { "••••••••" }
                                                                prop:value=move || password.get()
                                                                on:input=move |ev| {
                                                                    password.set(event_target_value(&ev));
                                                                    error_msg.set(None);
                                                                }
                                                                style="flex:1;"
                                                            />
                                                            <button
                                                                type="button"
                                                                class="btn quiet"
                                                                aria-label=move || if show_password.get() { "Hide password" } else { "Show password" }
                                                                on:click=move |_| show_password.update(|v| *v = !*v)
                                                            >
                                                                {move || view! { <Icon kind=if show_password.get() { IconKind::EyeOff } else { IconKind::Eye } size=15 /> }}
                                                            </button>
                                                        </div>
                                                    </div>
                                                })}

                                                <button
                                                    type="submit"
                                                    id="btn-auth-submit"
                                                    class="btn primary"
                                                    style="width:100%;justify-content:center;"
                                                    disabled=move || loading.get()
                                                >
                                                    {move || if loading.get() {
                                                        match mode.get() {
                                                            AuthMode::SignUp => "Creating Account…",
                                                            AuthMode::Forgot => "Sending Reset Link…",
                                                            AuthMode::SignIn => "Signing In…",
                                                        }
                                                    } else {
                                                        match mode.get() {
                                                            AuthMode::SignUp => "Create Account",
                                                            AuthMode::Forgot => "Send Reset Link",
                                                            AuthMode::SignIn => "Sign In",
                                                        }
                                                    }}
                                                </button>
                                            </form>
                                        </div>
                                    }.into_any()
                                }
                            }}
                        </div>
                    </div>
                </div>
            })
        }}
    }
}
