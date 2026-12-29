<script lang="ts">
	import favicon from '#lib/assets/favicon.svg';
    import Header from '#lib/components/header.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
	<link rel="preconnect" href="https://fonts.googleapis.com">
	<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous">
	<link href="https://fonts.googleapis.com/css2?family=Suez+One&family=Zen+Kaku+Gothic+New&display=swap" rel="stylesheet">
</svelte:head>

<style>
	:root {
		--main-width: max(80%, min(800px, 100%));
		--padding-s: 0.25rem;
		--padding-m: 0.5rem;
		--padding-l: 1rem;
		--padding-xl: 1.5rem;
		--lightgray: #eee;
		--gray: #aaa; 
		--darkgray: #555; 
		--accent-strong: #2ed;
		--accent-subtle: #bfe;
		--red: rgb(205, 51, 64);
		--deep-red: rgb(191, 15, 56);
	}
	:global {
		main {
			max-width: var(--main-width);
			margin-inline: auto;
		}
		body, .med {
			font-family: "Zen Kaku Gothic New", sans-serif;
		}
		body {
			background-image: url("/img/backdrop.svg");
		}
		body, html {
			margin: 0;
		}
		h1, h2, .big {
			font-family: "Suez One", serif;
		}
		.med {
			font-size: 1.5em;
		}
		.big {
			font-size: 2em;
		}
		button {
			transition: background-color 0.1s ease-out;
			padding: 1rem;
			font-size: large;
			border: none;
			font-family: "Zen Kaku Gothic New", sans-serif;
			background-color: var(--lightgray);
		}
		button:disabled {
			color: var(--gray);
		}

		button:disabled:hover {
			background-color: var(--lightgray);
		}

		.redbutton {
			background-color: var(--red);
			color: white;
		}

		.redbutton:hover {
			background-color: var(--deep-red);
		}
		button:hover {
			background-color: var(--accent-strong);
		}

	}

</style>
<Header></Header>
{@render children()}
