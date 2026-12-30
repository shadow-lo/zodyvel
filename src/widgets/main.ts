import { mount } from 'svelte';
import '../styles/base.css';
import './widgets.css';
import Widgets from './Widgets.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Widgets, { target: document.getElementById('app')! });
