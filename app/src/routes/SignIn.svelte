<script lang="ts">
  import { onMount } from 'svelte';
  import { signInWithGoogle, signInWithPassword } from '$lib/auth';
  import { Button } from '$lib/components/ui/button/index.js';
  import { Input } from '$lib/components/ui/input/index.js';
  import { Label } from '$lib/components/ui/label/index.js';
  import { Separator } from '$lib/components/ui/separator/index.js';

  let identifier = $state('');
  let password = $state('');
  let error = $state('');
  let loading = $state(false);

  onMount(() => {
    // Better Auth appends `?error=...` to errorCallbackURL after a failed OAuth sign-in.
    const params = new URLSearchParams(window.location.search);
    const oauthError = params.get('error');
    if (oauthError) {
      error = oauthError.replaceAll('_', ' ');
      params.delete('error');
      const next = params.toString();
      const path = window.location.pathname;
      window.history.replaceState({}, '', next ? `${path}?${next}` : path);
    }
  });

  async function onSubmit(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    loading = true;
    try {
      const result = await signInWithPassword(identifier, password);
      if (!result.ok) error = result.error;
    } catch {
      error = 'request failed';
    } finally {
      loading = false;
    }
  }

  async function onGoogle() {
    error = '';
    const result = await signInWithGoogle();
    if (!result.ok) error = result.error;
  }
</script>

<div class="flex flex-col gap-4">
  <Button
    variant="outline"
    class="w-full flex items-center gap-2 justify-center"
    onclick={onGoogle}
  >
    <svg class="size-4" viewBox="0 0 48 48" aria-hidden="true">
      <path
        fill="#EA4335"
        d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
      />
      <path
        fill="#4285F4"
        d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
      />
      <path
        fill="#FBBC05"
        d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
      />
      <path
        fill="#34A853"
        d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
      />
    </svg>
    Continue with Google
  </Button>

  <div class="relative">
    <Separator />
    <span
      class="bg-card text-muted-foreground absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 px-2 text-xs"
    >
      or
    </span>
  </div>

  <form class="flex flex-col gap-4" onsubmit={onSubmit}>
    <div class="flex flex-col gap-2">
      <Label for="identifier">Email or username</Label>
      <Input id="identifier" autocomplete="username" bind:value={identifier} required />
    </div>
    <div class="flex flex-col gap-2">
      <Label for="password">Password</Label>
      <Input
        id="password"
        type="password"
        autocomplete="current-password"
        bind:value={password}
        required
      />
    </div>
    {#if error}
      <p class="text-destructive text-sm" role="alert">{error}</p>
    {/if}
    <Button type="submit" class="w-full" disabled={loading}>
      {loading ? 'Signing in…' : 'Sign in'}
    </Button>
  </form>
</div>
