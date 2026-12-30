import { mount } from 'svelte';
import '../styles/base.css';
import './start.css';
import Start from './Start.svelte';
import './pixel-start.css';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Start, { target: document.getElementById('app')! });
