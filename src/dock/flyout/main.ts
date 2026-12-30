import { mount } from 'svelte';
import '../../styles/base.css';
import '../pixel-dock.css';
import './pixel-panel.css';
import Flyout from './Flyout.svelte';
import { watchLang } from '../../lib/i18n/watch';

watchLang();
mount(Flyout, { target: document.getElementById('app')! });
