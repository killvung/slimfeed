import type { Me } from './api/types';

export const session = $state<{ user: Me | null }>({ user: null });
