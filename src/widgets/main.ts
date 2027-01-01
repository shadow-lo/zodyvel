import { mount } from 'svelte';
import '../styles/base.css';
import './widgets.css';
import Widgets from './Widgets.svelte';
import { watchLang } from '../lib/i18n/watch';
import { watchFade } from '../lib/fade';

watchLang();
watchFade();
mount(Widgets, { target: document.getElementById('app')! });
