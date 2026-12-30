import { mount } from 'svelte';
import '../styles/base.css';
import AskBar from './AskBar.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(AskBar, { target: document.getElementById('app')! });
