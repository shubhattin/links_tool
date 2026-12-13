import { authClient } from './auth-client';
import { queryClient } from './query_client';

export type AuthUser = (typeof authClient.$Infer.Session)['user'];

/** Must match backend `ADMIN_ROLE` (auth-server `user.role`) */
export const ADMIN_ROLE = 'admin';

export function isAdminUser(user: AuthUser | null | undefined): user is AuthUser {
  return user?.role === ADMIN_ROLE;
}

export const AUTH_QUERY_KEY = ['auth', 'me'] as const;

/** Non-auth failures loading the current user (network, 5xx). */
export class AuthFetchError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'AuthFetchError';
  }
}

export async function fetchAuthUser(): Promise<AuthUser | null> {
  const { data, error } = await authClient.getSession();
  if (error) throw new AuthFetchError(error.message ?? 'failed to load session');
  return data?.user ?? null;
}

export const authQueryOptions = () => ({
  queryKey: AUTH_QUERY_KEY,
  queryFn: fetchAuthUser,
  retry: false
});

/** Re-read the session after sign-in. */
export async function reloadAuthUser() {
  await queryClient.invalidateQueries({ queryKey: AUTH_QUERY_KEY });
}

export async function signOut() {
  try {
    await authClient.signOut();
  } finally {
    queryClient.setQueryData(AUTH_QUERY_KEY, null);
    queryClient.removeQueries({ predicate: (q) => q.queryKey[0] !== AUTH_QUERY_KEY[0] });
  }
}

/** Email contains `@`; anything else is treated as a username. */
export async function signInWithPassword(identifier: string, password: string) {
  const id = identifier.trim();
  const { error } = id.includes('@')
    ? await authClient.signIn.email({ email: id, password })
    : await authClient.signIn.username({ username: id, password });
  if (error) return { ok: false as const, error: error.message ?? 'sign in failed' };
  await reloadAuthUser();
  return { ok: true as const };
}

export async function signInWithGoogle() {
  const origin = window.location.origin;
  const { error } = await authClient.signIn.social({
    provider: 'google',
    callbackURL: `${origin}/`,
    errorCallbackURL: `${origin}/`
  });
  if (error) return { ok: false as const, error: error.message ?? 'Google sign in failed' };
  return { ok: true as const };
}
