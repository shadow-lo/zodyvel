import { mount } from 'svelte';
import '../styles/base.css';
import AskBar from './AskBar.svelte';

mount(AskBar, { target: document.getElementById('app')! });
