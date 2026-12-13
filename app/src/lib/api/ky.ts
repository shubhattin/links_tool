import ky from 'ky';

/** Sends the shared auth-server session cookie with every API call. */
export const api = ky.create({
  credentials: 'include',
  retry: { limit: 1 }
});
