import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import AuthForm from './AuthForm.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('AuthForm', () => {
	it('register form requires a 12 character password and says so', () => {
		render(AuthForm, {
			title: 'Register',
			passwordAutocomplete: 'new-password',
			submit: vi.fn()
		});
		const password = screen.getByLabelText(/password/i);
		expect(password).toHaveAttribute('minlength', '12');
		expect(screen.getByText(/at least 12 characters/i)).toBeInTheDocument();
	});

	it('login form does not impose the new-password floor', () => {
		render(AuthForm, {
			title: 'Log in',
			passwordAutocomplete: 'current-password',
			submit: vi.fn()
		});
		const password = screen.getByLabelText(/password/i);
		expect(password).not.toHaveAttribute('minlength');
	});
});
