import { mount } from 'svelte';
import '../styles/base.css';
import Update from './Update.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Update, { target: document.getElementById('app')! });
